//! Records library events into the Activity history.
//!
//! One subscriber on the same event bus the orchestrator and notifications use,
//! so no worker needs a hook. [`describe`] maps an event to the row it should
//! produce (or nothing, for events that aren't worth showing), and the loop
//! writes it. A write that fails is logged and dropped: history is a
//! convenience and must never hold up the pipeline it observes.

use std::sync::Arc;
use std::time::Duration;

use riven_core::events::RivenEvent;
use riven_db::repo::activity::{self, NewActivity, kind};
use tokio::sync::broadcast;

use crate::JobQueue;

/// How often old history is pruned (also once at startup).
const PRUNE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// A row to record, before it is matched to the item's current title.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub kind: &'static str,
    pub media_item_id: i64,
    pub item_type: String,
    pub title: String,
    pub detail: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

fn item_type_name(t: impl std::fmt::Debug) -> String {
    format!("{t:?}").to_lowercase()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The activity row an event should produce, if any.
pub fn describe(event: &RivenEvent) -> Option<Draft> {
    match event {
        RivenEvent::ItemRequestCreated {
            item_id,
            request_type,
            requested_seasons,
            ..
        } => Some(Draft {
            kind: kind::REQUESTED,
            media_item_id: *item_id,
            item_type: item_type_name(request_type),
            title: "Unknown".into(),
            detail: requested_seasons
                .as_ref()
                .filter(|s| !s.is_empty())
                .map(|seasons| {
                    let list = seasons
                        .iter()
                        .map(i32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "Requested season{} {list}",
                        if seasons.len() == 1 { "" } else { "s" }
                    )
                }),
            metadata: None,
        }),
        RivenEvent::MediaItemScrapeSuccess {
            id,
            title,
            item_type,
            stream_count,
            ..
        } => Some(Draft {
            kind: kind::SCRAPED,
            media_item_id: *id,
            item_type: item_type_name(item_type),
            title: title.clone(),
            detail: Some(format!(
                "Found {}",
                plural(*stream_count, "release", "releases")
            )),
            metadata: Some(serde_json::json!({ "stream_count": stream_count })),
        }),
        RivenEvent::MediaItemScrapeErrorNoNewStreams {
            id,
            title,
            item_type,
            ..
        } => Some(Draft {
            kind: kind::NO_RELEASES,
            media_item_id: *id,
            item_type: item_type_name(item_type),
            title: title.clone(),
            detail: Some("No new releases found".into()),
            metadata: None,
        }),
        RivenEvent::MediaItemScrapeError {
            id,
            title,
            item_type,
            error,
            ..
        } => Some(Draft {
            kind: kind::SCRAPE_FAILED,
            media_item_id: *id,
            item_type: item_type_name(item_type),
            title: title.clone(),
            detail: Some(error.clone()),
            metadata: None,
        }),
        RivenEvent::MediaItemDownloadSuccess {
            id,
            title,
            item_type,
            plugin_name,
            provider,
            duration_seconds,
            ..
        } => Some(Draft {
            kind: kind::DOWNLOADED,
            media_item_id: *id,
            item_type: item_type_name(item_type),
            title: title.clone(),
            detail: Some(format!(
                "Downloaded via {}",
                provider.as_deref().unwrap_or(plugin_name)
            )),
            metadata: Some(serde_json::json!({
                "plugin": plugin_name,
                "provider": provider,
                "duration_seconds": duration_seconds,
            })),
        }),
        RivenEvent::MediaItemDownloadError {
            id,
            title,
            item_type,
            error,
            ..
        } => Some(Draft {
            kind: kind::DOWNLOAD_FAILED,
            media_item_id: *id,
            item_type: item_type_name(item_type),
            title: title.clone(),
            detail: Some(error.clone()),
            metadata: None,
        }),
        RivenEvent::MediaItemIndexError { id, error } => Some(Draft {
            kind: kind::INDEX_FAILED,
            media_item_id: *id,
            item_type: "movie".into(),
            title: "Unknown".into(),
            detail: Some(error.clone()),
            metadata: None,
        }),
        _ => None,
    }
}

async fn write(draft: Draft) {
    let result = activity::record_activity(NewActivity {
        kind: draft.kind,
        media_item_id: draft.media_item_id,
        item_type: &draft.item_type,
        title: &draft.title,
        detail: draft.detail,
        metadata: draft.metadata,
    })
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, kind = draft.kind, "failed to record activity");
    }
}

/// Start recording. Call once, after the queue exists.
pub fn spawn_recorder(queue: Arc<JobQueue>) {
    let mut events = queue.event_tx.subscribe();
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if let Some(draft) = describe(&event) {
                        write(draft).await;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(dropped)) => {
                    tracing::warn!(
                        dropped,
                        "activity recorder lagged; some events were not recorded"
                    );
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    tokio::spawn(async move {
        loop {
            match activity::prune_activity().await {
                Ok(0) => {}
                Ok(removed) => tracing::info!(removed, "pruned old activity history"),
                Err(error) => tracing::warn!(%error, "failed to prune activity history"),
            }
            tokio::time::sleep(PRUNE_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use riven_core::types::MediaItemType;

    #[test]
    fn a_download_names_the_provider_it_came_through() {
        let draft = describe(&RivenEvent::MediaItemDownloadSuccess {
            id: 7,
            title: "Show".into(),
            full_title: None,
            item_type: MediaItemType::Episode,
            year: None,
            imdb_id: None,
            tmdb_id: None,
            tvdb_id: None,
            poster_path: None,
            plugin_name: "usenet".into(),
            provider: Some("nzbget".into()),
            duration_seconds: 4.0,
        })
        .unwrap();
        assert_eq!(draft.kind, kind::DOWNLOADED);
        assert_eq!(draft.item_type, "episode");
        assert_eq!(draft.detail.as_deref(), Some("Downloaded via nzbget"));
    }

    #[test]
    fn one_release_is_singular() {
        let draft = describe(&RivenEvent::MediaItemScrapeSuccess {
            id: 1,
            title: "Film".into(),
            item_type: MediaItemType::Movie,
            stream_count: 1,
            tmdb_id: None,
            tvdb_id: None,
        })
        .unwrap();
        assert_eq!(draft.detail.as_deref(), Some("Found 1 release"));
    }

    #[test]
    fn events_that_are_not_history_produce_nothing() {
        assert!(describe(&RivenEvent::CoreStarted).is_none());
        assert!(describe(&RivenEvent::MediaItemIndexErrorIncorrectState { id: 1 }).is_none());
    }
}
