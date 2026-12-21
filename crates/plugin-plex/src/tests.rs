use super::*;

#[test]
fn playback_state_mapping_handles_known_plex_states() {
    assert_eq!(map_playback_state(Some("playing")), PlaybackState::Playing);
    assert_eq!(map_playback_state(Some("paused")), PlaybackState::Paused);
    assert_eq!(
        map_playback_state(Some("buffering")),
        PlaybackState::Buffering
    );
    assert_eq!(map_playback_state(Some("stopped")), PlaybackState::Idle);
    assert_eq!(map_playback_state(Some("idle")), PlaybackState::Unknown);
    assert_eq!(map_playback_state(None), PlaybackState::Unknown);
}

#[test]
fn playback_method_is_transcode_only_when_session_reports_transcoding() {
    assert_eq!(map_playback_method(true), PlaybackMethod::Transcode);
    assert_eq!(map_playback_method(false), PlaybackMethod::DirectPlay);
}

#[test]
fn plex_refresh_url_encoding_preserves_path_separators() {
    assert_eq!(
        urlencoding::encode("/mount/Movies/A Film (2024)"),
        "/mount/Movies/A%20Film%20%282024%29"
    );
}

#[test]
fn deep_link_query_value_encoding_escapes_path_separators() {
    // Unlike `encode`, this is for a value embedded *inside* another URL's
    // query string, where a literal `/` would be read as part of that outer
    // URL's own structure rather than as data.
    assert_eq!(
        urlencoding::encode_query_value("/library/metadata/12345"),
        "%2Flibrary%2Fmetadata%2F12345"
    );
}

#[test]
fn parse_guids_extracts_external_ids_and_primary_fallback() {
    let guids = vec![
        watchlist::PlexGuid {
            id: "plex://movie/abc".to_string(),
        },
        watchlist::PlexGuid {
            id: "imdb://tt1234567".to_string(),
        },
        watchlist::PlexGuid {
            id: "tmdb://42".to_string(),
        },
        watchlist::PlexGuid {
            id: "tvdb://".to_string(),
        },
    ];
    let parsed = parse_guids(&guids, Some("tvdb://999"));
    assert_eq!(parsed.imdb_id.as_deref(), Some("tt1234567"));
    assert_eq!(parsed.tmdb_id.as_deref(), Some("42"));
    assert_eq!(parsed.tvdb_id.as_deref(), Some("999"));
}

#[test]
fn watchlist_insertion_respects_toggles_and_leaves_external_request_id_none() {
    let movie_guids = WatchlistGuids {
        imdb_id: Some("tt111".to_string()),
        tmdb_id: Some("111".to_string()),
        tvdb_id: None,
    };
    let show_guids = WatchlistGuids {
        imdb_id: None,
        tmdb_id: None,
        tvdb_id: Some("222".to_string()),
    };
    let show_tmdb_only = WatchlistGuids {
        imdb_id: None,
        tmdb_id: Some("333".to_string()),
        tvdb_id: None,
    };

    let mut content = ContentCollection::default();
    assert!(insert_watchlist_item(
        &mut content,
        "movie",
        &movie_guids,
        true,
        false
    ));
    assert!(!insert_watchlist_item(
        &mut content,
        "show",
        &show_guids,
        true,
        false
    ));
    assert!(insert_watchlist_item(
        &mut content,
        "show",
        &show_guids,
        false,
        true
    ));
    assert!(!insert_watchlist_item(
        &mut content,
        "show",
        &show_tmdb_only,
        false,
        true
    ));
    assert!(needs_metadata_lookup("show", &show_tmdb_only, true, true));
    assert!(!needs_metadata_lookup("show", &show_guids, true, true));

    let resp = content.into_response();
    assert_eq!(resp.movies.len(), 1);
    assert_eq!(resp.shows.len(), 1);
    assert_eq!(resp.movies[0].external_request_id, None);
    assert_eq!(resp.shows[0].external_request_id, None);
    assert_eq!(
        resp.movies[0].requested_by.as_deref(),
        Some("Plex Watchlist")
    );
}

#[test]
fn watchlist_bool_default_and_poll_interval_helpers() {
    let mut settings = PluginSettings::load("__PLEX_WATCHLIST_UNIT_TEST__");
    settings.merge_db_override(&serde_json::json!({
        "watchlist": "true",
        "watchlistshows": "false"
    }));

    assert!(get_bool_or(&settings, "watchlist", false));
    assert!(get_bool_or(&settings, "watchlistmovies", true));
    assert!(!get_bool_or(&settings, "watchlistshows", true));

    let start = Instant::now();
    let interval = Duration::from_secs(600);
    assert!(should_poll(None, start, interval));
    assert!(!should_poll(
        Some(start),
        start + Duration::from_secs(599),
        interval
    ));
    assert!(should_poll(
        Some(start),
        start + Duration::from_secs(600),
        interval
    ));
}

#[test]
fn watchlist_guid_cache_ignores_empty_and_bounds_size() {
    let mut cache = HashMap::new();
    cache_guids(&mut cache, "empty".to_string(), WatchlistGuids::default());
    assert!(cache.is_empty());

    for i in 0..watchlist::MAX_GUID_CACHE_ENTRIES {
        cache_guids(
            &mut cache,
            format!("rk-{i}"),
            WatchlistGuids {
                tmdb_id: Some(i.to_string()),
                ..Default::default()
            },
        );
    }
    assert_eq!(cache.len(), watchlist::MAX_GUID_CACHE_ENTRIES);

    cache_guids(
        &mut cache,
        "overflow".to_string(),
        WatchlistGuids {
            tmdb_id: Some("99999".to_string()),
            ..Default::default()
        },
    );
    assert_eq!(cache.len(), 1);
    assert!(cache.contains_key("overflow"));
}

#[tokio::test]
async fn fetch_watchlist_pages_and_falls_back_to_metadata_endpoint() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind local test server");
    let addr = listener.local_addr().expect("local addr");

    let page1_items: Vec<serde_json::Value> = (0..watchlist::WATCHLIST_PAGE_SIZE)
        .map(|i| {
            serde_json::json!({
                "ratingKey": format!("m{i}"),
                "type": "movie",
                "title": format!("Movie {i}"),
                "Guid": [{"id": format!("tmdb://{}", 1000 + i)}]
            })
        })
        .collect();
    let page1 = serde_json::json!({
        "MediaContainer": {
            "totalSize": watchlist::WATCHLIST_PAGE_SIZE + 1,
            "Metadata": page1_items
        }
    })
    .to_string();
    let page2 = serde_json::json!({
        "MediaContainer": {
            "totalSize": watchlist::WATCHLIST_PAGE_SIZE + 1,
            "Metadata": [{
                "ratingKey": "show-1",
                "type": "show",
                "title": "Show Without Guids"
            }]
        }
    })
    .to_string();
    let metadata = serde_json::json!({
        "MediaContainer": {
            "Metadata": [{
                "ratingKey": "show-1",
                "type": "show",
                "title": "Show Without Guids",
                "Guid": [{"id": "tvdb://424242"}]
            }]
        }
    })
    .to_string();

    let server = tokio::spawn(async move {
        let mut saw_token_header = true;
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut buf = vec![0u8; 4096];
            let n = socket.read(&mut buf).await.expect("read");
            let req = String::from_utf8_lossy(&buf[..n]);
            let req_lower = req.to_ascii_lowercase();
            if !req_lower.contains("x-plex-token: secret-token") {
                saw_token_header = false;
            }
            let body = if req.contains("X-Plex-Container-Start=0") {
                &page1
            } else if req.contains("X-Plex-Container-Start=100") {
                &page2
            } else {
                &metadata
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        }
        saw_token_header
    });

    let http = riven_core::http::HttpClient::new(reqwest::Client::new());
    let base_url = format!("http://{addr}");
    let items = fetch_watchlist_items(&http, "secret-token", &base_url)
        .await
        .expect("fetch watchlist items");
    assert_eq!(items.len(), watchlist::WATCHLIST_PAGE_SIZE + 1);

    let last = items.last().expect("last item");
    assert!(parse_guids(&last.guids, last.primary_guid.as_deref()).is_empty());

    let fetched = fetch_discover_guids(&http, "secret-token", &base_url, &last.rating_key)
        .await
        .expect("fetch metadata guids");
    assert_eq!(fetched.tvdb_id.as_deref(), Some("424242"));

    assert!(server.await.expect("server task"));
}
