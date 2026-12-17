//! Degraded playback: serve a hole where a permanently dead article should
//! have been, instead of failing the read and stopping the stream.
//!
//! A single dead article in a 40 GB remux used to end playback. The read
//! returned `ArticleNotFound`, the FUSE read failed, and the player stopped —
//! even though the missing bytes are a fraction of a second of video that a
//! decoder would have skated over. Comet calls the same mechanism degraded
//! playback (`allow_degraded_playback` / `salvage_extents` in its
//! `session.rs`) and enables it by default; this is riven's version of it.
//!
//! Three rules keep it from turning a broken release into silent corruption:
//!
//! 1. **Only for articles confirmed dead on every provider.** A timeout, a
//!    transport error or a single provider's `430` is not a hole — it is a
//!    fetch that should be retried or failed. Only the pool's permanent-missing
//!    set qualifies, and it is only written when every provider agreed.
//! 2. **Only when the hole's exact length is known.** A hole of the wrong
//!    length shifts every byte after it within the read, which moves an MKV
//!    EBML signature or an MP4 `ftyp` box and fails the player's codec probe.
//!    Better to fail the read than to serve plausible-looking rubbish.
//! 3. **[`MAX_HOLES_PER_READ`] at most.** A couple of dead articles is a
//!    release worth playing; a read that needs more than that is a release
//!    worth re-grabbing, and it fails so that the usual read-failure handling
//!    gets to do exactly that.
//!
//! A salvaged read is deliberately **not** reported as a dead segment.
//! `report_dead_segment` drives read-time repair, which blacklists the release
//! and re-grabs it immediately, on the title currently being watched — so
//! reporting a hole would swap the file out from under the viewer and undo the
//! whole point of continuing. The scheduled availability scanner still finds
//! the release on its own tick, and defers its repair for as long as anything
//! is streaming it (see `ActiveStreams::is_streaming`), so the swap happens
//! once nobody is watching rather than never.

use std::sync::atomic::{AtomicBool, Ordering};

/// Holes one read may paper over before it gives up and fails.
///
/// One read is one read-ahead unit, which on an article origin is about one
/// article — so this is "skip a couple of dead articles", not "skip a couple
/// per file".
pub const MAX_HOLES_PER_READ: usize = 2;

/// On unless turned off, matching comet's `USENET_DEGRADED_PLAYBACK_ENABLED`.
/// The alternative default is that one dead article anywhere in a file ends
/// playback, which is the behaviour this exists to replace.
///
/// This is the value in force before settings are read, so it has to agree
/// with the `degradedplayback` default in `plugin-usenet` and with how
/// `riven-app` reads it — otherwise reads taken during startup would follow a
/// different policy from every read after.
static ENABLED: AtomicBool = AtomicBool::new(true);

/// Set from the `degradedplayback` setting. Read per-read, so a change takes
/// effect on the next read without restarting anything.
pub fn set_degraded_playback(enabled: bool) {
    if ENABLED.swap(enabled, Ordering::Relaxed) != enabled {
        tracing::info!(enabled, "usenet degraded playback setting changed");
    }
}

fn degraded_playback_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Bytes standing in for a permanently missing segment during degraded playback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GapFiller {
    #[default]
    Zeros,
    /// MPEG-TS null packets (188-byte stride), letting demuxers drop the gap
    /// and resync cleanly instead of chewing through raw zeros.
    Ts188,
    /// BDAV/M2TS null packets (4-byte zero timestamp + 188-byte null packet).
    Ts192,
}

const TS_NULL_HEADER: [u8; 4] = [0x47, 0x1F, 0xFF, 0x10];

impl GapFiller {
    pub(crate) fn for_filename(filename: &str) -> Self {
        let ext = filename.rsplit_once('.').map_or("", |(_, e)| e);
        if ext.eq_ignore_ascii_case("ts") {
            Self::Ts188
        } else if ext.eq_ignore_ascii_case("m2ts") || ext.eq_ignore_ascii_case("mts") {
            Self::Ts192
        } else {
            Self::Zeros
        }
    }

    /// Generate `len` filler bytes for a missing span starting at `file_offset`.
    /// Partial packets straddling either edge of the gap stay zero so a demuxer
    /// never discards real bytes adjacent to the hole.
    pub(crate) fn fill(self, file_offset: u64, len: usize) -> Vec<u8> {
        let mut out = vec![0u8; len];
        let (packet, prefix) = match self {
            Self::Zeros => return out,
            Self::Ts188 => (188usize, 0usize),
            Self::Ts192 => (192usize, 4usize),
        };
        let rem = (file_offset % packet as u64) as usize;
        let mut pos = if rem == 0 { 0 } else { packet - rem };
        while pos + packet <= len {
            out[pos + prefix..pos + prefix + TS_NULL_HEADER.len()].copy_from_slice(&TS_NULL_HEADER);
            pos += packet;
        }
        out
    }
}

/// One read's hole budget.
///
/// The enabled flag is snapshotted at construction so a settings flip mid-read
/// cannot make one half of an assembled buffer follow a different policy from
/// the other.
pub(crate) struct ReadSalvage {
    enabled: bool,
    used: usize,
    filler: GapFiller,
}

impl ReadSalvage {
    pub(crate) fn for_filename(filename: &str) -> Self {
        Self {
            enabled: degraded_playback_enabled(),
            used: 0,
            filler: GapFiller::for_filename(filename),
        }
    }

    /// A budget that never permits a hole.
    ///
    /// Ingest and header probing take this one. They exist to decide whether a
    /// release is worth committing to, and a hole would answer that question
    /// with bytes riven invented — a dead release would pass ingest and fail
    /// later, which is the failure mode availability probing exists to prevent.
    pub(crate) fn refusing() -> Self {
        Self {
            enabled: false,
            used: 0,
            filler: GapFiller::Zeros,
        }
    }

    /// A budget that permits holes regardless of the process-wide flag, so a
    /// test can exercise both policies without mutating global state that
    /// every other test in the binary shares.
    #[cfg(test)]
    pub(crate) fn allowing() -> Self {
        Self {
            enabled: true,
            used: 0,
            filler: GapFiller::Zeros,
        }
    }

    /// Claim a hole of `len` bytes. `false` means the caller must propagate the
    /// original error: degraded playback is off, the length is unknown, or this
    /// read has already used its budget.
    pub(crate) fn claim(&mut self, len: u64) -> bool {
        if !self.enabled || len == 0 || self.used >= MAX_HOLES_PER_READ {
            return false;
        }
        self.used += 1;
        true
    }

    /// Build the filler bytes for a claimed hole starting at `file_offset`.
    pub(crate) fn fill(&self, file_offset: u64, len: usize) -> Vec<u8> {
        self.filler.fill(file_offset, len)
    }

    /// Holes this read has papered over.
    pub(crate) fn used(&self) -> usize {
        self.used
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_gets_a_couple_of_holes_and_no_more() {
        let mut salvage = ReadSalvage::allowing();
        for _ in 0..MAX_HOLES_PER_READ {
            assert!(salvage.claim(700_000));
        }
        assert!(
            !salvage.claim(700_000),
            "a read past its budget must fail rather than keep faking bytes"
        );
        assert_eq!(salvage.used(), MAX_HOLES_PER_READ);
    }

    /// A hole of unknown length would shift every byte after it in the read.
    #[test]
    fn an_unknown_length_is_never_salvaged() {
        let mut salvage = ReadSalvage::allowing();
        assert!(!salvage.claim(0));
        assert_eq!(salvage.used(), 0);
    }

    #[test]
    fn a_disabled_budget_refuses_everything() {
        let mut salvage = ReadSalvage::refusing();
        assert!(!salvage.claim(700_000));
    }

    #[test]
    fn gap_filler_emits_aligned_mpeg_ts_and_m2ts_null_packets() {
        assert_eq!(GapFiller::for_filename("movie.mkv"), GapFiller::Zeros);
        assert_eq!(GapFiller::for_filename("clip.TS"), GapFiller::Ts188);
        assert_eq!(GapFiller::for_filename("disc.m2ts"), GapFiller::Ts192);

        // Start 10 bytes into a 188B packet: first 178 bytes stay zero, then one
        // complete aligned null packet at [178..366], trailing 10 bytes stay zero.
        let buf = GapFiller::Ts188.fill(10, 178 + 188 + 10);
        assert!(buf[..178].iter().all(|&b| b == 0));
        assert_eq!(&buf[178..182], &TS_NULL_HEADER);
        assert!(buf[182..].iter().all(|&b| b == 0));

        // M2TS: 4-byte zero timestamp prefix before the 4-byte null header.
        let m2ts = GapFiller::Ts192.fill(0, 192 * 2);
        assert_eq!(&m2ts[0..4], &[0, 0, 0, 0]);
        assert_eq!(&m2ts[4..8], &TS_NULL_HEADER);
        assert_eq!(&m2ts[192..196], &[0, 0, 0, 0]);
        assert_eq!(&m2ts[196..200], &TS_NULL_HEADER);
    }
}
