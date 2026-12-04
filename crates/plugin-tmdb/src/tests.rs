use super::*;

#[test]
fn content_rating_prefers_first_valid_us_certification() {
    let release_dates = TmdbReleaseDates {
        results: vec![
            TmdbReleaseDateCountry {
                iso_3166_1: "GB".to_string(),
                release_dates: vec![TmdbReleaseDateResult {
                    certification: "15".to_string(),
                    ..Default::default()
                }],
            },
            TmdbReleaseDateCountry {
                iso_3166_1: "US".to_string(),
                release_dates: vec![
                    TmdbReleaseDateResult {
                        certification: " ".to_string(),
                        ..Default::default()
                    },
                    TmdbReleaseDateResult {
                        certification: "PG-13".to_string(),
                        ..Default::default()
                    },
                ],
            },
        ],
    };

    assert_eq!(
        parse_content_rating_from_release_dates(&release_dates),
        Some(ContentRating::Pg13)
    );
}

#[test]
fn content_rating_falls_back_to_non_us_valid_certification() {
    let release_dates = TmdbReleaseDates {
        results: vec![TmdbReleaseDateCountry {
            iso_3166_1: "CA".to_string(),
            release_dates: vec![TmdbReleaseDateResult {
                certification: " TV-MA ".to_string(),
                ..Default::default()
            }],
        }],
    };

    assert_eq!(
        parse_content_rating_from_release_dates(&release_dates),
        Some(ContentRating::TvMa)
    );
}

#[test]
fn content_rating_rejects_unknown_values() {
    assert_eq!(ContentRating::parse("BBFC-15"), None);
}

fn release(kind: i32, date: &str) -> TmdbReleaseDateResult {
    TmdbReleaseDateResult {
        release_date: format!("{date}T00:00:00.000Z"),
        kind,
        ..Default::default()
    }
}

fn country(code: &str, releases: Vec<TmdbReleaseDateResult>) -> TmdbReleaseDateCountry {
    TmdbReleaseDateCountry {
        iso_3166_1: code.to_string(),
        release_dates: releases,
    }
}

#[test]
fn streaming_date_is_the_earliest_digital_or_physical_release_in_any_region() {
    let release_dates = TmdbReleaseDates {
        results: vec![
            country(
                "US",
                vec![release(3, "2026-10-02"), release(4, "2026-12-29")],
            ),
            country(
                "BR",
                vec![release(5, "2026-12-01"), release(4, "2027-01-05")],
            ),
        ],
    };
    assert_eq!(
        streaming_release_date(&release_dates),
        NaiveDate::from_ymd_opt(2026, 12, 1)
    );
}

#[test]
fn theatrical_premiere_and_tv_releases_are_not_a_streaming_date() {
    let release_dates = TmdbReleaseDates {
        results: vec![country(
            "US",
            vec![
                release(1, "2026-11-16"),
                release(3, "2026-11-20"),
                release(6, "2027-03-01"),
            ],
        )],
    };
    assert_eq!(streaming_release_date(&release_dates), None);
}

#[test]
fn an_unparseable_date_is_skipped() {
    let release_dates = TmdbReleaseDates {
        results: vec![country(
            "US",
            vec![
                release(4, "soon"),
                release(4, "2026-12-29"),
                TmdbReleaseDateResult {
                    kind: 4,
                    ..Default::default()
                },
            ],
        )],
    };
    assert_eq!(
        streaming_release_date(&release_dates),
        NaiveDate::from_ymd_opt(2026, 12, 29)
    );
}
