use super::*;
use chrono::{TimeZone, Utc};
use riven_core::types::{MediaItemState, ShowStatus};

fn media_item(item_type: MediaItemType, title: &str) -> MediaItem {
    MediaItem {
        id: 42,
        title: title.to_string(),
        full_title: None,
        imdb_id: None,
        tvdb_id: None,
        tmdb_id: None,
        poster_path: None,
        created_at: Utc.timestamp_opt(0, 0).single().expect("valid timestamp"),
        updated_at: None,
        indexed_at: None,
        scraped_at: None,
        scraped_times: 0,
        aliases: None,
        network: None,
        country: None,
        language: None,
        is_anime: false,
        aired_at: None,
        streaming_at: None,
        aired_at_utc: None,
        network_timezone: None,
        year: None,
        genres: None,
        rating: None,
        content_rating: None,
        state: MediaItemState::Unreleased,
        failed_attempts: 0,
        last_scrape_attempt_at: None,
        scene_season_number: None,
        scene_episode_number: None,
        item_type,
        is_requested: false,
        show_status: None::<ShowStatus>,
        season_number: None,
        is_special: None,
        parent_id: None,
        episode_number: None,
        absolute_number: None,
        runtime: None,
        item_request_id: None,
        active_stream_id: None,
        manual_scrape_only: false,
    }
}

#[test]
fn summaries_include_movie_year_and_episode_context() {
    let mut movie = media_item(MediaItemType::Movie, "Dune");
    movie.year = Some(2021);
    assert_eq!(build_summary(&movie), "Dune (2021)");

    let mut episode = media_item(MediaItemType::Episode, "The Beginning");
    episode.full_title = Some("Example Show".to_string());
    episode.season_number = Some(2);
    episode.episode_number = Some(3);
    assert_eq!(
        build_summary(&episode),
        "Example Show - S02E03: The Beginning"
    );
}

#[test]
fn ical_text_is_escaped_and_folded() {
    assert_eq!(
        escape_text("Title, with; chars\\and\nline\r"),
        "Title\\, with\\; chars\\\\and\\nline"
    );

    let folded = fold_line(&format!("SUMMARY:{}", "a".repeat(80)));
    assert!(folded.contains("\r\n "));
    assert!(folded.ends_with("\r\n"));
}

#[test]
fn build_ical_skips_items_without_air_date() {
    let missing = media_item(MediaItemType::Movie, "No Date");
    let mut dated = media_item(MediaItemType::Movie, "With Date");
    dated.aired_at = chrono::NaiveDate::from_ymd_opt(2026, 4, 16);

    let ical = build_ical(&[missing, dated]);

    assert!(ical.contains("BEGIN:VCALENDAR\r\n"));
    assert!(ical.contains("SUMMARY:With Date\r\n"));
    assert!(!ical.contains("No Date"));
}

#[test]
fn entry_from_row_resolves_episode_title_streaming_date_and_poster() {
    let ep_row = riven_db::entities::CalendarRow {
        id: 101,
        item_type: MediaItemType::Episode,
        state: MediaItemState::Unreleased,
        title: "The Innovator".into(),
        show_title: "Fallout".into(),
        aired_at: chrono::NaiveDate::from_ymd_opt(2026, 12, 16),
        aired_at_utc: Some(Utc.with_ymd_and_hms(2026, 12, 16, 20, 0, 0).unwrap()),
        streaming_at: None,
        season_number: Some(2),
        episode_number: Some(1),
        tmdb_id: None,
        tvdb_id: Some("422284".into()),
        poster_path: Some("/fallout.jpg".into()),
        network: Some("Amazon".into()),
    };
    let ep = entry_from_row(ep_row);
    assert_eq!(ep.item_type, "episode");
    assert_eq!(ep.episode_title.as_deref(), Some("The Innovator"));
    assert_eq!(ep.streaming_at, None);
    assert!(
        ep.aired_at_utc
            .as_deref()
            .unwrap()
            .starts_with("2026-12-16")
    );
    assert!(ep.poster_path.as_deref().unwrap().contains("/fallout.jpg"));
    assert_eq!(ep.network.as_deref(), Some("Amazon"));

    let movie_row = riven_db::entities::CalendarRow {
        id: 202,
        item_type: MediaItemType::Movie,
        state: MediaItemState::Scraped,
        title: "Digger".into(),
        show_title: "Digger".into(),
        aired_at: chrono::NaiveDate::from_ymd_opt(2026, 9, 28),
        aired_at_utc: None,
        streaming_at: chrono::NaiveDate::from_ymd_opt(2026, 12, 29),
        season_number: None,
        episode_number: None,
        tmdb_id: Some("1248832".into()),
        tvdb_id: None,
        poster_path: None,
        network: None,
    };
    let mv = entry_from_row(movie_row);
    assert_eq!(mv.episode_title, None);
    assert_eq!(mv.aired_at.as_deref(), Some("2026-09-28"));
    assert_eq!(mv.streaming_at.as_deref(), Some("2026-12-29"));
}
