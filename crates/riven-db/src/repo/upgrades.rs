//! Quality upgrades: finding recently released items whose downloaded file is
//! below the resolution their ranking profile wants, so they can be searched
//! again for something better.
//!
//! The cutoff lives on the profile (`ranking_profiles.upgrade_cutoff`). A file
//! counts as below it when its resolution — the entry's own, else its release's —
//! ranks lower. A file whose resolution is unknown is never upgraded: guessing
//! would search for better forever.

use std::collections::HashMap;

use anyhow::Result;
use sea_orm::{DbBackend, FromQueryResult, Statement};

use crate::orm;

/// The resolutions a cutoff can name, lowest first.
pub const CUTOFFS: [&str; 3] = ["720p", "1080p", "2160p"];

/// How far back, from an item's air date, upgrade searches go.
pub const UPGRADE_WINDOW_DAYS: i64 = 30;

/// Each item is looked at for an upgrade at most this often.
pub const UPGRADE_RECHECK_HOURS: i64 = 24;

/// A comparable height for a resolution label (`2160p`, `1080i`, `4k`…), or
/// `None` when it is unknown or unrecognised.
pub fn resolution_rank(label: &str) -> Option<i32> {
    let label = label.trim().to_ascii_lowercase();
    if label == "4k" || label == "uhd" {
        return Some(2160);
    }
    let digits: String = label.chars().take_while(char::is_ascii_digit).collect();
    let rest = &label[digits.len()..];
    if digits.is_empty() || !matches!(rest, "p" | "i") {
        return None;
    }
    digits.parse().ok()
}

/// Whether `current` is known to be below `cutoff`.
pub fn is_below_cutoff(current: Option<&str>, cutoff: &str) -> bool {
    match (current.and_then(resolution_rank), resolution_rank(cutoff)) {
        (Some(have), Some(want)) => have < want,
        _ => false,
    }
}

/// Every profile's cutoff, by profile name; profiles without one are absent.
pub async fn profile_cutoffs() -> Result<HashMap<String, String>> {
    #[derive(FromQueryResult)]
    struct Row {
        name: String,
        upgrade_cutoff: String,
    }
    let rows = Row::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        "SELECT name, upgrade_cutoff FROM ranking_profiles WHERE upgrade_cutoff IS NOT NULL",
    ))
    .all(orm())
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.name, r.upgrade_cutoff))
        .collect())
}

/// Set (or with `None`, clear) a profile's cutoff. Returns whether the profile
/// exists. Anything not in [`CUTOFFS`] is rejected.
pub async fn set_profile_cutoff(profile: &str, cutoff: Option<&str>) -> Result<bool> {
    if let Some(cutoff) = cutoff {
        anyhow::ensure!(
            CUTOFFS.contains(&cutoff),
            "a cutoff is one of {}",
            CUTOFFS.join(", ")
        );
    }
    let result = sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE ranking_profiles SET upgrade_cutoff = $2, updated_at = NOW() WHERE name = $1",
            vec![profile.into(), cutoff.map(str::to_owned).into()],
        ),
    )
    .await?;
    Ok(result.rows_affected() > 0)
}

/// A downloaded file below its profile's cutoff.
#[derive(Debug, Clone, FromQueryResult)]
pub struct UpgradeCandidate {
    pub media_item_id: i64,
    pub profile_name: String,
    pub cutoff: String,
    /// The file's resolution label, if known.
    pub current_resolution: Option<String>,
    /// The release the file came from, so an upgrade never re-picks it.
    pub current_stream_id: Option<i64>,
}

/// The completed, wanted movies and episodes released within
/// [`UPGRADE_WINDOW_DAYS`] that have a file below its profile's cutoff and
/// haven't been checked within [`UPGRADE_RECHECK_HOURS`] — least recently
/// checked first, at most `limit` items. Where an item has several below-cutoff
/// files, the lowest-resolution one is returned.
pub async fn upgrade_candidates(limit: usize) -> Result<Vec<UpgradeCandidate>> {
    let rows = UpgradeCandidate::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"
        SELECT m.id AS media_item_id,
               fe.ranking_profile_name AS profile_name,
               rp.upgrade_cutoff AS cutoff,
               COALESCE(fe.resolution, s.parsed_data->>'resolution') AS current_resolution,
               fe.stream_id AS current_stream_id
        FROM media_items m
        JOIN filesystem_entries fe ON fe.media_item_id = m.id AND fe.entry_type = 'media'
        JOIN ranking_profiles rp
          ON rp.name = fe.ranking_profile_name
         AND rp.upgrade_cutoff IS NOT NULL
         AND rp.enabled
        LEFT JOIN streams s ON s.id = fe.stream_id
        WHERE m.item_type::text IN ('movie', 'episode')
          AND m.state::text = 'completed'
          AND m.is_requested
          AND NOT m.manual_scrape_only
          AND fe.pin_state NOT IN ('queued', 'pinning', 'pinned')
          AND NOT EXISTS (
              SELECT 1 FROM filesystem_entries pinned_fe
              WHERE pinned_fe.media_item_id = m.id
                AND pinned_fe.entry_type = 'media'
                AND pinned_fe.pin_state IN ('queued', 'pinning', 'pinned')
          )
          AND m.aired_at >= CURRENT_DATE - make_interval(days => $1)
          AND (m.last_upgrade_check_at IS NULL
               OR m.last_upgrade_check_at < NOW() - make_interval(hours => $2))
        ORDER BY m.last_upgrade_check_at NULLS FIRST, m.id
        "#,
        vec![
            (UPGRADE_WINDOW_DAYS as i32).into(),
            (UPGRADE_RECHECK_HOURS as i32).into(),
        ],
    ))
    .all(orm())
    .await?;
    Ok(pick_candidates(rows, limit))
}

/// The lowest below-cutoff file for one item, regardless of when it aired or was
/// last checked — what an upgrade search already under way works from.
pub async fn item_upgrade_target(media_item_id: i64) -> Result<Option<UpgradeCandidate>> {
    let rows = UpgradeCandidate::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"
        SELECT fe.media_item_id,
               fe.ranking_profile_name AS profile_name,
               rp.upgrade_cutoff AS cutoff,
               COALESCE(fe.resolution, s.parsed_data->>'resolution') AS current_resolution,
               fe.stream_id AS current_stream_id
        FROM filesystem_entries fe
        JOIN ranking_profiles rp
          ON rp.name = fe.ranking_profile_name
         AND rp.upgrade_cutoff IS NOT NULL
         AND rp.enabled
        LEFT JOIN streams s ON s.id = fe.stream_id
        WHERE fe.media_item_id = $1
          AND fe.entry_type = 'media'
          AND fe.pin_state NOT IN ('queued', 'pinning', 'pinned')
          AND NOT EXISTS (
              SELECT 1 FROM filesystem_entries pinned_fe
              WHERE pinned_fe.media_item_id = $1
                AND pinned_fe.entry_type = 'media'
                AND pinned_fe.pin_state IN ('queued', 'pinning', 'pinned')
          )
        "#,
        vec![media_item_id.into()],
    ))
    .all(orm())
    .await?;
    Ok(pick_candidates(rows, 1).into_iter().next())
}

/// Keep the files that are below their cutoff, one per item (the lowest), in the
/// order given, up to `limit` items.
fn pick_candidates(rows: Vec<UpgradeCandidate>, limit: usize) -> Vec<UpgradeCandidate> {
    let mut picked: Vec<UpgradeCandidate> = Vec::new();
    for row in rows {
        if !is_below_cutoff(row.current_resolution.as_deref(), &row.cutoff) {
            continue;
        }
        let rank = |c: &UpgradeCandidate| {
            c.current_resolution
                .as_deref()
                .and_then(resolution_rank)
                .unwrap_or(i32::MAX)
        };
        if let Some(index) = picked
            .iter()
            .position(|p| p.media_item_id == row.media_item_id)
        {
            if rank(&row) < rank(&picked[index]) {
                picked[index] = row;
            }
        } else if picked.len() < limit {
            picked.push(row);
        }
    }
    picked
}

/// Note that the upgrade search has just looked at an item.
pub async fn mark_upgrade_checked(media_item_id: i64) -> Result<()> {
    sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE media_items SET last_upgrade_check_at = NOW() WHERE id = $1",
            vec![media_item_id.into()],
        ),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: i64, current: Option<&str>, cutoff: &str) -> UpgradeCandidate {
        UpgradeCandidate {
            media_item_id: id,
            profile_name: "p".into(),
            cutoff: cutoff.into(),
            current_resolution: current.map(str::to_owned),
            current_stream_id: None,
        }
    }

    #[test]
    fn resolutions_compare_by_height() {
        assert_eq!(resolution_rank("2160p"), Some(2160));
        assert_eq!(resolution_rank("4K"), Some(2160));
        assert_eq!(resolution_rank("1080i"), Some(1080));
        assert_eq!(resolution_rank(" 720P "), Some(720));
        assert_eq!(resolution_rank("unknown"), None);
        assert_eq!(resolution_rank(""), None);
        assert_eq!(resolution_rank("1080"), None);
    }

    #[test]
    fn only_a_known_lower_resolution_is_below_the_cutoff() {
        assert!(is_below_cutoff(Some("720p"), "1080p"));
        assert!(is_below_cutoff(Some("480p"), "720p"));
        assert!(!is_below_cutoff(Some("1080p"), "1080p"));
        assert!(!is_below_cutoff(Some("2160p"), "1080p"));
        // Unknown is never upgraded, whatever the cutoff.
        assert!(!is_below_cutoff(Some("unknown"), "2160p"));
        assert!(!is_below_cutoff(None, "2160p"));
        // A cutoff that isn't a resolution never matches.
        assert!(!is_below_cutoff(Some("720p"), "best"));
    }

    #[test]
    fn candidates_are_one_per_item_lowest_first_and_limited() {
        let rows = vec![
            candidate(1, Some("1080p"), "2160p"),
            candidate(1, Some("720p"), "2160p"),
            candidate(2, Some("2160p"), "2160p"), // already at the cutoff
            candidate(3, Some("unknown"), "1080p"), // can't tell
            candidate(4, Some("480p"), "1080p"),
            candidate(5, Some("720p"), "1080p"),
        ];
        let picked = pick_candidates(rows, 2);
        let ids: Vec<i64> = picked.iter().map(|c| c.media_item_id).collect();
        assert_eq!(ids, vec![1, 4]);
        assert_eq!(picked[0].current_resolution.as_deref(), Some("720p"));
    }

    #[test]
    fn cutoffs_are_ordered_lowest_first() {
        let ranks: Vec<i32> = CUTOFFS.iter().filter_map(|c| resolution_rank(c)).collect();
        assert_eq!(ranks, vec![720, 1080, 2160]);
    }
}
