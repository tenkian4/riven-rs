//! "Why wasn't this found?": what the last search for an item turned up, where
//! candidates were lost, and a plain-words reading of it.
//!
//! The scrape pipeline records a small report per item (how many scrapers
//! answered, how many releases came back, how many survived ranking). Combined
//! with the item's current facts (blacklist, linked releases, failed attempts),
//! [`diagnose`] says what is most likely stopping the item from downloading.

use anyhow::Result;
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{DbBackend, FromQueryResult, Statement};

use crate::orm;

/// Step one, when the scrapers have answered: who was asked, who failed, who had
/// results. Overwrites any earlier report for the item and resets the counts the
/// parse step fills in.
pub async fn record_scrape_answers(
    media_item_id: i64,
    asked: usize,
    failed: usize,
    with_results: usize,
) -> Result<()> {
    sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            r#"
            INSERT INTO item_scrape_reports
                (media_item_id, scraped_at, scrapers_asked, scrapers_failed, scrapers_with_results,
                 candidates, accepted, new_streams, parsed)
            VALUES ($1, NOW(), $2, $3, $4, 0, 0, 0, FALSE)
            ON CONFLICT (media_item_id) DO UPDATE SET
                scraped_at = NOW(),
                scrapers_asked = EXCLUDED.scrapers_asked,
                scrapers_failed = EXCLUDED.scrapers_failed,
                scrapers_with_results = EXCLUDED.scrapers_with_results,
                candidates = 0, accepted = 0, new_streams = 0, parsed = FALSE
            "#,
            vec![
                media_item_id.into(),
                (asked as i32).into(),
                (failed as i32).into(),
                (with_results as i32).into(),
            ],
        ),
    )
    .await?;
    Ok(())
}

/// Step two, after ranking: how many releases came back, how many passed, how
/// many were new. Does nothing if step one never ran for this item.
pub async fn record_scrape_parsed(
    media_item_id: i64,
    candidates: usize,
    accepted: usize,
    new_streams: usize,
) -> Result<()> {
    sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            r#"
            UPDATE item_scrape_reports
               SET candidates = $2, accepted = $3, new_streams = $4, parsed = TRUE
             WHERE media_item_id = $1
            "#,
            vec![
                media_item_id.into(),
                (candidates as i32).into(),
                (accepted as i32).into(),
                (new_streams as i32).into(),
            ],
        ),
    )
    .await?;
    Ok(())
}

/// Everything [`diagnose`] reads about one item.
#[derive(Debug, Clone, Default, FromQueryResult)]
pub struct DiagnosisFacts {
    pub item_type: String,
    pub state: String,
    pub is_requested: bool,
    pub manual_scrape_only: bool,
    pub failed_attempts: i32,
    pub aired_at: Option<NaiveDate>,
    pub streaming_at: Option<NaiveDate>,
    pub indexed_at: Option<DateTime<Utc>>,
    pub scraped_at: Option<DateTime<Utc>>,
    /// Downloaded media files directly attached to the item.
    pub files: i64,
    /// Downloaded media files on child episodes (for shows and seasons).
    pub child_files: i64,
    /// Requested non-special episodes that have already aired with no file yet.
    pub missing_aired_episodes: i64,
    /// Earliest upcoming air date among child episodes (for shows and seasons).
    pub next_episode_aired_at: Option<NaiveDate>,
    /// Releases attached to the item, how many of those are blacklisted for it,
    /// and how many remain usable.
    pub linked_streams: i64,
    pub blacklisted_streams: i64,
    pub usable_streams: i64,
    /// The last search's report, if one was recorded.
    pub report_at: Option<DateTime<Utc>>,
    pub scrapers_asked: Option<i32>,
    pub scrapers_failed: Option<i32>,
    pub scrapers_with_results: Option<i32>,
    pub candidates: Option<i32>,
    pub accepted: Option<i32>,
    pub new_streams: Option<i32>,
    pub parsed: Option<bool>,
    /// The latest download failure recorded in the activity history.
    pub last_download_error: Option<String>,
}

/// The facts for one item, or `None` if there is no such item.
pub async fn diagnosis_facts(media_item_id: i64) -> Result<Option<DiagnosisFacts>> {
    Ok(
        DiagnosisFacts::find_by_statement(Statement::from_sql_and_values(
            DbBackend::Postgres,
            r#"
            SELECT m.item_type::text AS item_type,
                   m.state::text AS state,
                   m.is_requested,
                   m.manual_scrape_only,
                   m.failed_attempts,
                   m.aired_at,
                   m.streaming_at,
                   m.indexed_at,
                   m.scraped_at,
                   (SELECT COUNT(*) FROM filesystem_entries f
                     WHERE f.media_item_id = m.id AND f.entry_type = 'media') AS files,
                   CASE
                       WHEN m.item_type = 'season' THEN (
                           SELECT COUNT(*) FROM media_items ep
                           JOIN filesystem_entries f
                             ON f.media_item_id = ep.id AND f.entry_type = 'media'
                           WHERE ep.parent_id = m.id AND ep.item_type = 'episode'
                       )
                       WHEN m.item_type = 'show' THEN (
                           SELECT COUNT(*) FROM media_items sea
                           JOIN media_items ep
                             ON ep.parent_id = sea.id AND ep.item_type = 'episode'
                           JOIN filesystem_entries f
                             ON f.media_item_id = ep.id AND f.entry_type = 'media'
                           WHERE sea.parent_id = m.id AND sea.item_type = 'season'
                       )
                       ELSE 0
                   END AS child_files,
                   CASE
                       WHEN m.item_type = 'season' THEN (
                           SELECT COUNT(*) FROM media_items ep
                           WHERE ep.parent_id = m.id
                             AND ep.item_type = 'episode'
                             AND ep.is_requested = true
                             AND ep.aired_at IS NOT NULL
                             AND ep.aired_at <= CURRENT_DATE
                             AND NOT EXISTS (
                                 SELECT 1 FROM filesystem_entries f
                                 WHERE f.media_item_id = ep.id AND f.entry_type = 'media'
                             )
                       )
                       WHEN m.item_type = 'show' THEN (
                           SELECT COUNT(*) FROM media_items sea
                           JOIN media_items ep
                             ON ep.parent_id = sea.id AND ep.item_type = 'episode'
                           WHERE sea.parent_id = m.id
                             AND sea.item_type = 'season'
                             AND sea.season_number IS DISTINCT FROM 0
                             AND ep.is_requested = true
                             AND ep.aired_at IS NOT NULL
                             AND ep.aired_at <= CURRENT_DATE
                             AND NOT EXISTS (
                                 SELECT 1 FROM filesystem_entries f
                                 WHERE f.media_item_id = ep.id AND f.entry_type = 'media'
                             )
                       )
                       ELSE 0
                   END AS missing_aired_episodes,
                   CASE
                       WHEN m.item_type = 'season' THEN (
                           SELECT MIN(ep.aired_at) FROM media_items ep
                           WHERE ep.parent_id = m.id
                             AND ep.item_type = 'episode'
                             AND ep.aired_at > CURRENT_DATE
                       )
                       WHEN m.item_type = 'show' THEN COALESCE(
                           (
                               SELECT MIN(ep.aired_at) FROM media_items sea
                               JOIN media_items ep
                                 ON ep.parent_id = sea.id AND ep.item_type = 'episode'
                               WHERE sea.parent_id = m.id
                                 AND sea.item_type = 'season'
                                 AND sea.season_number IS DISTINCT FROM 0
                                 AND ep.aired_at > CURRENT_DATE
                           ),
                           (
                               SELECT MIN(ep.aired_at) FROM media_items sea
                               JOIN media_items ep
                                 ON ep.parent_id = sea.id AND ep.item_type = 'episode'
                               WHERE sea.parent_id = m.id
                                 AND sea.item_type = 'season'
                                 AND ep.aired_at > CURRENT_DATE
                           )
                       )
                       ELSE NULL
                   END AS next_episode_aired_at,
                   (SELECT COUNT(*) FROM media_item_streams s
                     WHERE s.media_item_id = m.id) AS linked_streams,
                   (SELECT COUNT(*) FROM media_item_blacklisted_streams b
                     WHERE b.media_item_id = m.id) AS blacklisted_streams,
                   (SELECT COUNT(*) FROM media_item_streams s
                     WHERE s.media_item_id = m.id
                       AND NOT EXISTS (SELECT 1 FROM media_item_blacklisted_streams b
                                        WHERE b.media_item_id = m.id
                                          AND b.stream_id = s.stream_id)) AS usable_streams,
                   r.scraped_at AS report_at,
                   r.scrapers_asked, r.scrapers_failed, r.scrapers_with_results,
                   r.candidates, r.accepted, r.new_streams, r.parsed,
                   (SELECT a.detail FROM activity_events a
                     WHERE a.media_item_id = m.id AND a.kind = 'download_failed'
                     ORDER BY a.created_at DESC, a.id DESC LIMIT 1) AS last_download_error
            FROM media_items m
            LEFT JOIN item_scrape_reports r ON r.media_item_id = m.id
            WHERE m.id = $1
            "#,
            vec![media_item_id.into()],
        ))
        .one(orm())
        .await?,
    )
}

/// How worried to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Nothing wrong: it is fine, or simply not time yet.
    Info,
    /// Something is stopping it that a person can probably change.
    Warning,
    /// Something is broken or has given up.
    Problem,
}

/// A reading of the facts: one headline, the reasoning, and what to try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    pub severity: Severity,
    pub headline: String,
    /// What was found, in order, each a sentence.
    pub details: Vec<String>,
    /// What a person could do about it.
    pub suggestions: Vec<String>,
}

impl Diagnosis {
    fn new(severity: Severity, headline: &str) -> Self {
        Self {
            severity,
            headline: headline.to_owned(),
            details: Vec::new(),
            suggestions: Vec::new(),
        }
    }

    fn detail(mut self, text: impl Into<String>) -> Self {
        self.details.push(text.into());
        self
    }

    fn suggest(mut self, text: &str) -> Self {
        self.suggestions.push(text.to_owned());
        self
    }
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn display_download_error(raw: &str) -> &str {
    // Normalise legacy activity wording recorded before multi-source downloads
    // so older items don't keep showing a torrent-specific reason in Diagnosis.
    if raw == "no valid torrent found after trying cached candidates" {
        "no usable release found after trying available candidates"
    } else {
        raw
    }
}

/// What is most likely stopping this item from downloading. `max_attempts` is
/// the configured limit of failed searches before Riven gives up (0 = none).
pub fn diagnose(f: &DiagnosisFacts, today: NaiveDate, max_attempts: u32) -> Diagnosis {
    diagnose_for(f, today, max_attempts, true)
}

/// Like [`diagnose`], with explicit streaming-date wait policy awareness.
pub fn diagnose_for(
    f: &DiagnosisFacts,
    today: NaiveDate,
    max_attempts: u32,
    wait_for_streaming: bool,
) -> Diagnosis {
    use Severity::{Info, Problem, Warning};

    if f.files > 0 {
        return Diagnosis::new(Info, "Already downloaded")
            .detail(format!("It has {}.", plural(f.files, "file", "files")));
    }
    if matches!(f.item_type.as_str(), "show" | "season")
        && f.child_files > 0
        && f.missing_aired_episodes == 0
        && f.next_episode_aired_at.is_none()
    {
        return Diagnosis::new(Info, "Already downloaded").detail(format!(
            "It has {}.",
            plural(f.child_files, "episode file", "episode files")
        ));
    }
    if !f.is_requested {
        return Diagnosis::new(Info, "Not requested")
            .detail("Riven only searches for items that are wanted.")
            .suggest("Request it to have Riven look for it.");
    }
    if f.state == "paused" {
        return Diagnosis::new(Info, "Paused")
            .detail("Paused items aren't searched for.")
            .suggest("Resume it to let Riven search again.");
    }
    if f.state == "unreleased" || f.aired_at.is_some_and(|d| d > today) {
        let mut d = Diagnosis::new(Info, "Not released yet");
        if f.item_type == "movie" {
            if wait_for_streaming && let Some(streaming) = f.streaming_at.filter(|&d| d > today) {
                match f.aired_at.filter(|&a| a != streaming) {
                    Some(aired) if aired > today => {
                        d = d.detail(format!(
                            "Theatrical release is {aired}, with streaming scheduled for {streaming}; Riven starts searching when streaming arrives."
                        ));
                    }
                    _ => {
                        d = d.detail(format!(
                            "It releases on {streaming}; Riven starts searching then."
                        ));
                    }
                }
            } else if let Some(date) = f.aired_at {
                d = d.detail(format!(
                    "It releases on {date}; Riven starts searching then."
                ));
            } else {
                d = d.detail(
                    "Release date isn't announced yet; Riven will search once a release date is available.",
                );
            }
        } else if let Some(date) = f.aired_at.or(f.next_episode_aired_at) {
            d = d.detail(format!("It airs on {date}; Riven starts searching then."));
        } else {
            d = d
                .detail("Air date isn't announced yet; Riven will check periodically for updates.");
        }
        return d;
    }
    if wait_for_streaming
        && f.item_type == "movie"
        && let Some(streaming) = f.streaming_at.filter(|&d| d > today)
    {
        let mut d = Diagnosis::new(Info, "Waiting for streaming release").detail(format!(
            "Its streaming release is scheduled for {streaming}; Riven holds automatic searching until then."
        ));
        if let Some(aired) = f.aired_at.filter(|&a| a <= today) {
            d = d.detail(format!("Theatrical release was {aired}."));
        }
        return d.suggest(
            "Run a manual scrape to check for releases earlier, or turn off streaming-date waiting in Settings.",
        );
    }
    if f.indexed_at.is_none() && matches!(f.item_type.as_str(), "movie" | "show") {
        return Diagnosis::new(Info, "Waiting for its details")
            .detail("Riven hasn't looked this title up yet, so it can't search for it.");
    }
    if f.manual_scrape_only {
        return Diagnosis::new(Warning, "Automatic search is off for this item")
            .detail("A manual scrape turned off the automatic retry for it.")
            .suggest(
                "Reset the item to bring automatic searching back, or pick a release manually.",
            );
    }

    let Some(asked) = f.scrapers_asked else {
        // Shows and seasons are scraped at season/episode granularity rather
        // than storing a single show-level scrape report, so derive status
        // from child episode counts and upcoming air dates when available.
        if matches!(f.item_type.as_str(), "show" | "season")
            && f.scraped_at.is_none()
            && f.linked_streams == 0
        {
            if f.missing_aired_episodes > 0 {
                let mut d =
                    Diagnosis::new(Warning, "Some aired episodes are missing").detail(format!(
                        "{} yet.",
                        plural(
                            f.missing_aired_episodes,
                            "aired episode has no file",
                            "aired episodes have no file"
                        )
                    ));
                if f.child_files > 0 {
                    d = d.detail(format!(
                        "{} already downloaded.",
                        plural(f.child_files, "episode file is", "episode files are")
                    ));
                }
                if let Some(next_date) = f.next_episode_aired_at {
                    d = d.detail(format!("The next upcoming episode airs on {next_date}."));
                }
                return d
                    .suggest("Open an episode's Diagnosis for episode-level details, or run a manual scrape.");
            }
            if let Some(next_date) = f.next_episode_aired_at {
                let mut d = Diagnosis::new(Info, "Waiting for next episode");
                if f.child_files > 0 {
                    d = d.detail(format!(
                        "{} already downloaded; the next episode airs on {next_date}.",
                        plural(f.child_files, "episode file is", "episode files are")
                    ));
                } else {
                    d = d.detail(format!(
                        "The next episode airs on {next_date}; Riven starts searching then."
                    ));
                }
                return d;
            }
        }
        // No report: it was last searched before reports existed, or never.
        if f.scraped_at.is_none() && f.linked_streams == 0 {
            return Diagnosis::new(Info, "Not searched yet")
                .detail("Riven hasn't searched for this yet; it will on its next pass.");
        }
        return from_current_state(f, max_attempts);
    };
    let failed = f.scrapers_failed.unwrap_or(0);
    let with_results = f.scrapers_with_results.unwrap_or(0);
    let candidates = f.candidates.unwrap_or(0);
    let accepted = f.accepted.unwrap_or(0);
    let parsed = f.parsed.unwrap_or(false);
    let when = f
        .report_at
        .map(|t| format!(" (last searched {})", t.format("%Y-%m-%d %H:%M UTC")))
        .unwrap_or_default();

    if asked == 0 {
        return Diagnosis::new(Problem, "No scrapers are enabled")
            .detail(format!("Nothing was asked to look for it{when}."))
            .suggest(
                "Enable at least one scraper plugin (Torrentio, Comet, Newznab…) in Settings.",
            );
    }
    if failed >= asked {
        return Diagnosis::new(Problem, "Every scraper failed or was rate-limited")
            .detail(format!(
                "{} didn't answer{when}.",
                plural(i64::from(asked), "scraper", "scrapers")
            ))
            .suggest("Check the scrapers' status in Logs, then retry the item.");
    }
    if !parsed {
        return Diagnosis::new(Info, "Search in progress")
            .detail("The scrapers answered and the results are still being sorted.");
    }
    if candidates == 0 {
        return Diagnosis::new(Warning, "The scrapers found nothing for this title")
            .detail(format!(
                "{} answered, {} had results{when}.",
                plural(i64::from(asked - failed), "scraper", "scrapers"),
                with_results
            ))
            .detail(if failed > 0 {
                format!(
                    "{} didn't answer, so it may be worth another try.",
                    plural(i64::from(failed), "scraper", "scrapers")
                )
            } else {
                "No scraper returned a release at all.".to_owned()
            })
            .suggest(
                "It may not exist on your indexers yet; try again later, or run a manual scrape.",
            )
            .suggest(
                "Check the title and its IDs are right, and that the scrapers cover this content.",
            );
    }
    if accepted == 0 {
        return Diagnosis::new(Warning, "Releases were found, but none passed your ranking rules")
            .detail(format!(
                "{} came back{when}; every one was rejected as the wrong title or season, or by your resolution, quality or language rules.",
                plural(i64::from(candidates), "release", "releases")
            ))
            .suggest("Run a manual scrape to see the releases and pick one yourself.")
            .suggest("Or loosen the ranking profile (allowed resolutions, quality, language).");
    }
    if f.linked_streams > 0 && f.usable_streams == 0 {
        return Diagnosis::new(Warning, "Every candidate release is blacklisted")
            .detail(format!(
                "{} passed ranking{when}, and all of them are blacklisted for this item.",
                plural(i64::from(accepted), "release", "releases")
            ))
            .suggest(
                "Open this item's blacklist to see why, and take one off if it was a mistake.",
            );
    }
    from_current_state(f, max_attempts)
}

/// The reading when it comes down to current state: giving up, failing
/// downloads, or simply waiting its turn.
fn from_current_state(f: &DiagnosisFacts, max_attempts: u32) -> Diagnosis {
    use Severity::{Info, Problem, Warning};

    if f.linked_streams > 0 && f.usable_streams == 0 {
        return Diagnosis::new(Warning, "Every candidate release is blacklisted")
            .detail(format!(
                "{} attached, and all are blacklisted for this item.",
                plural(f.linked_streams, "release is", "releases are")
            ))
            .suggest(
                "Open this item's blacklist to see why, and take one off if it was a mistake.",
            );
    }
    if max_attempts > 0 && f.failed_attempts >= max_attempts as i32 {
        let mut d =
            Diagnosis::new(Problem, "Riven gave up after repeated failures").detail(format!(
                "{} failed attempts, the limit is {max_attempts}.",
                f.failed_attempts
            ));
        if let Some(error) = &f.last_download_error {
            d = d.detail(format!(
                "The last failure: {}",
                display_download_error(error)
            ));
        }
        return d.suggest("Retry the item to try again from scratch.");
    }
    if f.usable_streams > 0 {
        let mut d = if let Some(error) = &f.last_download_error {
            Diagnosis::new(Warning, "Downloads of its releases are failing").detail(format!(
                "The last failure: {}",
                display_download_error(error)
            ))
        } else {
            Diagnosis::new(Info, "Releases are waiting to be downloaded").detail(format!(
                "{} available to try.",
                plural(f.usable_streams, "usable release", "usable releases")
            ))
        };
        if f.blacklisted_streams > 0 {
            d = d.detail(format!(
                "{} already blacklisted for it.",
                plural(f.blacklisted_streams, "release is", "releases are")
            ));
        }
        return d.suggest("Retry the item, or run a manual scrape to pick a release yourself.");
    }
    Diagnosis::new(Warning, "Nothing usable was found")
        .detail("The last search left no usable release for this item.")
        .detail("More detail appears after its next search.")
        .suggest("Run a manual scrape, or retry the item.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    /// A requested, indexed, aired movie that was searched and has a report.
    fn searched() -> DiagnosisFacts {
        DiagnosisFacts {
            item_type: "movie".into(),
            state: "scraped".into(),
            is_requested: true,
            indexed_at: Some(Utc::now()),
            scraped_at: Some(Utc::now()),
            report_at: Some(Utc::now()),
            scrapers_asked: Some(3),
            scrapers_failed: Some(0),
            scrapers_with_results: Some(2),
            candidates: Some(40),
            accepted: Some(5),
            new_streams: Some(5),
            parsed: Some(true),
            linked_streams: 5,
            usable_streams: 5,
            ..Default::default()
        }
    }

    fn headline(f: &DiagnosisFacts) -> String {
        diagnose(f, today(), 5).headline
    }

    #[test]
    fn a_downloaded_item_needs_no_diagnosis() {
        let f = DiagnosisFacts {
            files: 2,
            ..searched()
        };
        assert_eq!(headline(&f), "Already downloaded");
    }

    #[test]
    fn unwanted_paused_and_unreleased_are_not_failures() {
        let unrequested = DiagnosisFacts {
            is_requested: false,
            ..searched()
        };
        assert_eq!(headline(&unrequested), "Not requested");
        let paused = DiagnosisFacts {
            state: "paused".into(),
            ..searched()
        };
        assert_eq!(headline(&paused), "Paused");
        let future = DiagnosisFacts {
            aired_at: NaiveDate::from_ymd_opt(2027, 1, 1),
            ..searched()
        };
        assert_eq!(diagnose(&future, today(), 5).severity, Severity::Info);
        assert_eq!(headline(&future), "Not released yet");
    }

    #[test]
    fn the_funnel_names_where_candidates_were_lost() {
        let none = DiagnosisFacts {
            candidates: Some(0),
            accepted: Some(0),
            linked_streams: 0,
            usable_streams: 0,
            ..searched()
        };
        assert_eq!(headline(&none), "The scrapers found nothing for this title");

        let rejected = DiagnosisFacts {
            accepted: Some(0),
            linked_streams: 0,
            usable_streams: 0,
            ..searched()
        };
        assert_eq!(
            headline(&rejected),
            "Releases were found, but none passed your ranking rules"
        );

        let blacklisted = DiagnosisFacts {
            blacklisted_streams: 5,
            usable_streams: 0,
            ..searched()
        };
        assert_eq!(
            headline(&blacklisted),
            "Every candidate release is blacklisted"
        );
    }

    #[test]
    fn scrapers_that_never_answered_are_a_problem_not_an_empty_result() {
        let down = DiagnosisFacts {
            scrapers_failed: Some(3),
            scrapers_with_results: Some(0),
            candidates: Some(0),
            ..searched()
        };
        let d = diagnose(&down, today(), 5);
        assert_eq!(d.severity, Severity::Problem);
        assert_eq!(d.headline, "Every scraper failed or was rate-limited");

        let none_enabled = DiagnosisFacts {
            scrapers_asked: Some(0),
            ..searched()
        };
        assert_eq!(headline(&none_enabled), "No scrapers are enabled");
    }

    #[test]
    fn giving_up_and_failing_downloads_are_reported() {
        let gave_up = DiagnosisFacts {
            failed_attempts: 5,
            ..searched()
        };
        assert_eq!(headline(&gave_up), "Riven gave up after repeated failures");

        let failing = DiagnosisFacts {
            last_download_error: Some("no cached provider".into()),
            ..searched()
        };
        let d = diagnose(&failing, today(), 5);
        assert_eq!(d.headline, "Downloads of its releases are failing");
        assert!(d.details[0].contains("no cached provider"));

        // With no limit configured, attempts never count as giving up.
        assert_eq!(
            diagnose(&gave_up, today(), 0).headline,
            "Releases are waiting to be downloaded"
        );
    }

    #[test]
    fn an_item_searched_before_reports_existed_falls_back_to_current_state() {
        let old = DiagnosisFacts {
            scrapers_asked: None,
            report_at: None,
            ..searched()
        };
        assert_eq!(headline(&old), "Releases are waiting to be downloaded");

        let old_empty = DiagnosisFacts {
            linked_streams: 0,
            usable_streams: 0,
            ..old.clone()
        };
        assert_eq!(headline(&old_empty), "Nothing usable was found");

        let never = DiagnosisFacts {
            scraped_at: None,
            linked_streams: 0,
            usable_streams: 0,
            ..old
        };
        assert_eq!(headline(&never), "Not searched yet");
    }

    #[test]
    fn manual_only_items_say_so() {
        let f = DiagnosisFacts {
            manual_scrape_only: true,
            ..searched()
        };
        assert_eq!(headline(&f), "Automatic search is off for this item");
    }

    #[test]
    fn unreleased_movies_and_streaming_waits_state_release_dates() {
        let unreleased_movie = DiagnosisFacts {
            item_type: "movie".into(),
            state: "unreleased".into(),
            aired_at: Some(NaiveDate::from_ymd_opt(2028, 3, 16).unwrap()),
            ..searched()
        };
        let d = diagnose(&unreleased_movie, today(), 5);
        assert_eq!(d.headline, "Not released yet");
        assert!(d.details[0].contains("releases on 2028-03-16"));

        let awaiting_streaming = DiagnosisFacts {
            item_type: "movie".into(),
            state: "scraped".into(),
            aired_at: Some(NaiveDate::from_ymd_opt(2026, 9, 28).unwrap()),
            streaming_at: Some(NaiveDate::from_ymd_opt(2026, 12, 29).unwrap()),
            scrapers_asked: None,
            report_at: None,
            ..searched()
        };
        let d_wait = diagnose_for(&awaiting_streaming, today(), 5, true);
        assert_eq!(d_wait.severity, Severity::Info);
        assert_eq!(d_wait.headline, "Waiting for streaming release");
        assert!(d_wait.details[0].contains("2026-12-29"));
        assert!(d_wait.details[1].contains("2026-09-28"));

        // When streaming-date waiting is disabled, Riven falls through to normal download state.
        let d_no_wait = diagnose_for(&awaiting_streaming, today(), 5, false);
        assert_eq!(d_no_wait.headline, "Releases are waiting to be downloaded");
    }

    #[test]
    fn ongoing_shows_report_next_air_date_and_missing_aired_episodes() {
        let waiting_next = DiagnosisFacts {
            item_type: "show".into(),
            state: "ongoing".into(),
            scraped_at: None,
            scrapers_asked: None,
            report_at: None,
            linked_streams: 0,
            usable_streams: 0,
            child_files: 10,
            missing_aired_episodes: 0,
            next_episode_aired_at: Some(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()),
            ..searched()
        };
        let d = diagnose(&waiting_next, today(), 5);
        assert_eq!(d.severity, Severity::Info);
        assert_eq!(d.headline, "Waiting for next episode");
        assert!(d.details[0].contains("10 episode files"));
        assert!(d.details[0].contains("2026-12-23"));

        let missing_aired = DiagnosisFacts {
            missing_aired_episodes: 2,
            ..waiting_next
        };
        let d_missing = diagnose(&missing_aired, today(), 5);
        assert_eq!(d_missing.severity, Severity::Warning);
        assert_eq!(d_missing.headline, "Some aired episodes are missing");
        assert!(d_missing.details[0].contains("2 aired episodes"));
    }

    #[test]
    fn legacy_torrent_download_error_is_normalised() {
        let f = DiagnosisFacts {
            last_download_error: Some(
                "no valid torrent found after trying cached candidates".into(),
            ),
            ..searched()
        };
        let d = diagnose(&f, today(), 5);
        assert!(
            d.details[0].contains("no usable release found after trying available candidates"),
            "unexpected detail: {:?}",
            d.details
        );
        assert!(!d.details[0].contains("valid torrent"));
    }
}
