use anyhow::Result;

use riven_core::types::*;
use riven_db::entities::MediaItem;
use riven_db::repo;

/// Whether a given `season_number` should be tracked/created for a show
/// request. Specials (`season 0`) are only included if explicitly listed in
/// `requested_seasons`. When `requested_seasons` is `None`, all non-special
/// seasons are included. Otherwise a non-special season matches if it is
/// explicitly listed or meets `include_future_seasons_from` (e.g. "Season 3
/// and future seasons").
pub fn is_season_requested(
    season_number: i32,
    requested_seasons: Option<&[i32]>,
    include_future_seasons_from: Option<i32>,
) -> bool {
    if season_number == 0 {
        return requested_seasons.is_some_and(|s| s.contains(&0));
    }
    match requested_seasons {
        None => true,
        Some(seasons) => {
            seasons.contains(&season_number)
                || include_future_seasons_from.is_some_and(|from| from > 0 && season_number >= from)
        }
    }
}

/// Persist the metadata returned by an indexer plugin. State recomputation is
/// handled by DB triggers — every `media_items` insert/update fires the
/// state-derivation pipeline automatically.
pub async fn apply_indexed_media_item(
    item: &MediaItem,
    indexed: &IndexedMediaItem,
    requested_seasons: Option<&[i32]>,
    include_future_seasons_from: Option<i32>,
) -> Result<()> {
    repo::update_media_item_index(item.id, indexed).await?;

    if let Some(request_id) = item.item_request_id {
        repo::backfill_item_request_external_ids(
            request_id,
            indexed.imdb_id.as_deref(),
            indexed.tvdb_id.as_deref(),
            indexed.tmdb_id.as_deref(),
        )
        .await?;
    }

    if item.item_type == MediaItemType::Movie {
        return Ok(());
    }

    if item.item_type == MediaItemType::Show
        && let Some(seasons) = &indexed.seasons
    {
        for season_data in seasons {
            let season_requested = is_season_requested(
                season_data.number,
                requested_seasons,
                include_future_seasons_from,
            );

            if requested_seasons.is_some() && !season_requested {
                continue;
            }

            let season = repo::create_season(
                item.id,
                season_data.number,
                season_data.title.as_deref(),
                season_data.tvdb_id.as_deref(),
                season_data.number == 0,
                item.item_request_id,
                season_requested,
            )
            .await?;

            for ep_data in &season_data.episodes {
                repo::create_episode(
                    season.id,
                    ep_data.number,
                    ep_data.title.as_deref(),
                    ep_data.tvdb_id.as_deref(),
                    ep_data.aired_at,
                    ep_data.aired_at_utc,
                    ep_data.runtime,
                    ep_data.absolute_number,
                    item.item_request_id,
                    season_requested,
                    Some(season_data.number),
                    ep_data.scene,
                )
                .await?;
            }
        }

        if let Some(request_id) = item.item_request_id {
            repo::recompute_is_partial_request(request_id, item.id).await?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_season_requested;

    #[test]
    fn season_3_and_future_seasons_skips_earlier_seasons_and_specials() {
        assert!(!is_season_requested(0, Some(&[3]), Some(4)));
        assert!(!is_season_requested(1, Some(&[3]), Some(4)));
        assert!(!is_season_requested(2, Some(&[3]), Some(4)));
        assert!(is_season_requested(3, Some(&[3]), Some(4)));
        assert!(is_season_requested(4, Some(&[3]), Some(4)));
        assert!(is_season_requested(7, Some(&[3]), Some(4)));
    }

    #[test]
    fn explicit_seasons_without_future_skips_unlisted_seasons() {
        assert!(is_season_requested(1, Some(&[1]), None));
        assert!(!is_season_requested(2, Some(&[1]), None));
    }

    #[test]
    fn all_seasons_request_includes_all_regular_seasons_but_not_specials() {
        assert!(!is_season_requested(0, None, None));
        assert!(is_season_requested(1, None, None));
        assert!(is_season_requested(5, None, None));
    }
}
