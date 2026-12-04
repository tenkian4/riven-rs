use chrono::{DateTime, Duration, NaiveDate, Utc};

/// How movie searches are paced between the theatrical release and the date a
/// copy can exist. A movie is requested and indexed with its theatrical date,
/// but it is rarely available to download until it reaches streaming, weeks or
/// months later, so searching at the normal rate in between finds nothing.
///
/// Keep `MOVIE_STREAMING_GATE_SQL`'s SQL twin in `riven-db` in step with
/// [`MovieStreamingPolicy::check_delay`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovieStreamingPolicy {
    /// Once TMDB lists a streaming date, do not search before it.
    pub wait_for_streaming_date: bool,
    /// While TMDB lists none, search at most this often (days). `0` searches at
    /// the normal rate.
    pub unknown_check_days: u64,
    /// The slow checks stop this many days after the theatrical date, so a film
    /// that never gets a streaming date is not searched weekly forever.
    pub window_days: u64,
}

impl Default for MovieStreamingPolicy {
    fn default() -> Self {
        Self {
            wait_for_streaming_date: true,
            unknown_check_days: 7,
            window_days: 120,
        }
    }
}

/// Upper bound on the day counts, far beyond any real setting, so the date
/// arithmetic below cannot overflow.
const MAX_DAYS: u64 = 36_500;

fn days(n: u64) -> Duration {
    Duration::days(n.min(MAX_DAYS) as i64)
}

fn midnight_utc(date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(0, 0, 0)
        .expect("midnight is valid")
        .and_utc()
}

impl MovieStreamingPolicy {
    /// Whether the movie's streaming date is still to come or still unknown
    /// within the slow-check window: the metadata is worth refreshing, since a
    /// date may be listed or moved.
    pub fn awaiting_streaming_date(
        &self,
        streaming_at: Option<NaiveDate>,
        aired_at: Option<NaiveDate>,
        today: NaiveDate,
    ) -> bool {
        match streaming_at {
            Some(date) => date > today,
            None => aired_at.is_some_and(|aired| aired + days(self.window_days) > today),
        }
    }

    /// How long an automatic search for this movie should still wait, or
    /// `None` to search now.
    ///
    /// - A known streaming date in the future: until that date (when waiting is
    ///   on).
    /// - No streaming date, within the window after the theatrical date: until
    ///   the last search is `unknown_check_days` old. A movie never searched
    ///   yet is searched straight away.
    pub fn check_delay(
        &self,
        streaming_at: Option<NaiveDate>,
        aired_at: Option<NaiveDate>,
        last_scrape_attempt_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Option<Duration> {
        match streaming_at {
            Some(date) => {
                let until = midnight_utc(date);
                (self.wait_for_streaming_date && until > now).then(|| until - now)
            }
            None => {
                if self.unknown_check_days == 0 {
                    return None;
                }
                let in_window =
                    aired_at.is_some_and(|aired| aired + days(self.window_days) > now.date_naive());
                let next = last_scrape_attempt_at? + days(self.unknown_check_days);
                (in_window && next > now).then(|| next - now)
            }
        }
    }
}

/// Runtime-configurable scheduling policy for delayed re-index jobs.
#[derive(Clone, Default)]
pub struct ReindexConfig {
    pub schedule_offset_minutes: u64,
    pub unknown_air_date_offset_days: u64,
    pub reconcile_scheduled_reindexes: bool,
    pub movie_streaming: MovieStreamingPolicy,
}

impl From<&crate::settings::RivenSettings> for ReindexConfig {
    fn from(s: &crate::settings::RivenSettings) -> Self {
        Self {
            schedule_offset_minutes: s.schedule_offset_minutes,
            unknown_air_date_offset_days: s.unknown_air_date_offset_days,
            reconcile_scheduled_reindexes: s.reconcile_scheduled_reindexes,
            movie_streaming: MovieStreamingPolicy {
                wait_for_streaming_date: s.movie_wait_for_streaming_date,
                unknown_check_days: s.movie_unknown_streaming_check_days,
                window_days: s.movie_streaming_window_days,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn at(y: i32, m: u32, day: u32, hour: u32) -> DateTime<Utc> {
        d(y, m, day).and_hms_opt(hour, 0, 0).unwrap().and_utc()
    }

    #[test]
    fn a_future_streaming_date_holds_the_search_until_that_day() {
        let policy = MovieStreamingPolicy::default();
        let now = at(2026, 12, 4, 12);
        assert_eq!(
            policy.check_delay(Some(d(2026, 12, 29)), Some(d(2026, 10, 2)), None, now),
            Some(at(2026, 12, 29, 0) - now)
        );
    }

    #[test]
    fn a_streaming_date_that_has_arrived_does_not_hold_the_search() {
        let policy = MovieStreamingPolicy::default();
        let now = at(2026, 12, 29, 0);
        assert_eq!(
            policy.check_delay(Some(d(2026, 12, 29)), Some(d(2026, 10, 2)), None, now),
            None
        );
    }

    #[test]
    fn waiting_for_the_streaming_date_can_be_turned_off() {
        let policy = MovieStreamingPolicy {
            wait_for_streaming_date: false,
            ..Default::default()
        };
        assert_eq!(
            policy.check_delay(
                Some(d(2026, 12, 29)),
                Some(d(2026, 10, 2)),
                None,
                at(2026, 12, 4, 12)
            ),
            None
        );
    }

    #[test]
    fn without_a_streaming_date_searches_are_spaced_by_the_check_interval() {
        let policy = MovieStreamingPolicy::default();
        let now = at(2026, 12, 4, 12);
        let aired = Some(d(2026, 11, 20));
        // Searched two days ago: five of the seven days remain.
        assert_eq!(
            policy.check_delay(None, aired, Some(now - Duration::days(2)), now),
            Some(Duration::days(5))
        );
        // Last searched eight days ago: due.
        assert_eq!(
            policy.check_delay(None, aired, Some(now - Duration::days(8)), now),
            None
        );
    }

    #[test]
    fn a_movie_never_searched_is_searched_straight_away() {
        let policy = MovieStreamingPolicy::default();
        assert_eq!(
            policy.check_delay(None, Some(d(2026, 11, 20)), None, at(2026, 12, 4, 12)),
            None
        );
    }

    #[test]
    fn the_slow_checks_end_with_the_window() {
        let policy = MovieStreamingPolicy::default();
        let now = at(2026, 12, 4, 12);
        // Theatrical release 200 days ago, window 120 days: back to the normal rate.
        assert_eq!(
            policy.check_delay(
                None,
                Some(d(2026, 5, 18)),
                Some(now - Duration::hours(1)),
                now
            ),
            None
        );
    }

    #[test]
    fn a_check_interval_of_zero_searches_at_the_normal_rate() {
        let policy = MovieStreamingPolicy {
            unknown_check_days: 0,
            ..Default::default()
        };
        let now = at(2026, 12, 4, 12);
        assert_eq!(
            policy.check_delay(
                None,
                Some(d(2026, 11, 20)),
                Some(now - Duration::hours(1)),
                now
            ),
            None
        );
    }

    #[test]
    fn metadata_is_refreshed_while_the_streaming_date_is_to_come_or_unknown() {
        let policy = MovieStreamingPolicy::default();
        let today = d(2026, 12, 4);
        assert!(policy.awaiting_streaming_date(Some(d(2026, 12, 29)), None, today));
        assert!(!policy.awaiting_streaming_date(Some(d(2026, 12, 1)), None, today));
        assert!(policy.awaiting_streaming_date(None, Some(d(2026, 11, 20)), today));
        assert!(!policy.awaiting_streaming_date(None, Some(d(2026, 5, 18)), today));
        assert!(!policy.awaiting_streaming_date(None, None, today));
    }
}
