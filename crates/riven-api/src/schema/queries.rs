mod activity;
mod anilist;
mod blacklist;
mod diagnostics;
mod external_ids;
mod indexer_stats;
mod insights;
pub(crate) mod logs;
mod media;
mod pin;
mod queues;
mod ratings;
pub(crate) mod settings;
mod tmdb;
mod trakt;
mod tvdb;
mod usenet_health;

use async_graphql::MergedObject;

pub use activity::ActivityQuery;
pub use anilist::CoreAnilistQuery;
pub use blacklist::{BlacklistQuery, StreamSource};
pub use diagnostics::DiagnosticsQuery;
pub use external_ids::CoreExternalIdsQuery;
pub use indexer_stats::IndexerStatsQuery;
pub use insights::InsightsQuery;
pub use logs::LogsQuery;
pub use media::MediaQuery;
pub use pin::PinQuery;
pub use queues::QueuesQuery;
pub use ratings::CoreRatingsQuery;
pub use settings::CoreSettingsQuery;
pub use tmdb::CoreTmdbQuery;
pub use trakt::CoreTraktQuery;
pub use tvdb::CoreTvdbQuery;
pub use usenet_health::UsenetHealthQuery;

use crate::schema::auth::ViewerQuery;

#[derive(MergedObject, Default)]
pub struct CoreQuery(
    ViewerQuery,
    MediaQuery,
    CoreSettingsQuery,
    CoreTmdbQuery,
    CoreAnilistQuery,
    CoreExternalIdsQuery,
    CoreRatingsQuery,
    CoreTraktQuery,
    CoreTvdbQuery,
    LogsQuery,
    UsenetHealthQuery,
    IndexerStatsQuery,
    QueuesQuery,
    BlacklistQuery,
    ActivityQuery,
    DiagnosticsQuery,
    InsightsQuery,
    PinQuery,
);
