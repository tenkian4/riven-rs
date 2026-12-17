use anyhow::Result;
use chrono::Utc;
use riven_core::entities::media_items;
use riven_core::types::*;
use sea_orm::ExprTrait;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, FromQueryResult, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect, Statement,
};

use crate::entities::*;
use crate::orm;

pub async fn list_seasons(show_id: i64) -> Result<Vec<MediaItem>> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Season))
        .filter(media_items::Column::ParentId.eq(show_id))
        .order_by_asc(media_items::Column::SeasonNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?)
}

/// List seasons for a show, excluding season 0 (specials).
pub async fn list_seasons_excluding_specials(show_id: i64) -> Result<Vec<MediaItem>> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Season))
        .filter(media_items::Column::ParentId.eq(show_id))
        .filter(
            media_items::Column::SeasonNumber
                .is_null()
                .or(media_items::Column::SeasonNumber.ne(0)),
        )
        .order_by_asc(media_items::Column::SeasonNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?)
}

/// Find an episode by the parent show's TVDB ID, episode number, and optional season number.
/// When `season_number` is `None`, looks up by absolute episode numbering.
pub async fn find_episode_by_show_tvdb(
    tvdb_id: &str,
    episode_number: i32,
    season_number: Option<i32>,
) -> Result<Option<MediaItem>> {
    // Two-level self-join (episode→season→show) plus a CASE that switches the
    // match between absolute and season/episode numbering — keep raw. Enum
    // columns cast to ::text for the MediaItem projection.
    let sql = r#"SELECT ep.*,
                  ep.content_rating::text AS content_rating,
                  ep.state::text          AS state,
                  ep.item_type::text      AS item_type,
                  ep.show_status::text    AS show_status
           FROM media_items ep
           INNER JOIN media_items season ON season.id = ep.parent_id AND season.item_type = 'season'
           INNER JOIN media_items show ON show.id = season.parent_id AND show.item_type = 'show'
           WHERE ep.item_type = 'episode'
             AND show.tvdb_id = $1
             AND (
               CASE WHEN $3::integer IS NULL
                    THEN ep.absolute_number = $2
                    ELSE ep.episode_number = $2 AND season.season_number = $3
               END
             )
           ORDER BY season.season_number, ep.episode_number
           LIMIT 1"#;
    Ok(MediaItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        [tvdb_id.into(), episode_number.into(), season_number.into()],
    ))
    .one(orm())
    .await?)
}

/// Count episodes in a season.
pub async fn count_episodes_in_season(season_id: i64) -> Result<i64> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Episode))
        .filter(media_items::Column::ParentId.eq(season_id))
        .count(orm())
        .await
        .map(|c| i64::try_from(c).unwrap_or(i64::MAX))?)
}

/// Episodes for several seasons at once, grouped by season id.
///
/// Batch form of [`list_episodes`]: a season-pack persist walks every season of
/// a show, and one query per season turns a single persist into a chain of
/// sequential round trips. Each season's episodes keep `list_episodes`'
/// episode-number ordering; seasons with no episodes are absent from the map.
pub async fn list_episodes_for_seasons(
    season_ids: &[i64],
) -> Result<std::collections::HashMap<i64, Vec<MediaItem>>> {
    if season_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }

    let episodes = media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Episode))
        .filter(media_items::Column::ParentId.is_in(season_ids.iter().copied()))
        .order_by_asc(media_items::Column::ParentId)
        .order_by_asc(media_items::Column::EpisodeNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?;

    let mut grouped: std::collections::HashMap<i64, Vec<MediaItem>> =
        std::collections::HashMap::new();
    for episode in episodes {
        if let Some(season_id) = episode.parent_id {
            grouped.entry(season_id).or_default().push(episode);
        }
    }
    Ok(grouped)
}

/// Season ids from `season_ids` that have at least one episode.
///
/// Batch form of asking [`count_episodes_in_season`] (or `list_episodes`) per
/// season. Callers that only need "does this season have episodes?" across a
/// whole show should use this — a show with 20 seasons otherwise costs 20
/// sequential round trips to answer one boolean.
pub async fn seasons_with_episodes(season_ids: &[i64]) -> Result<std::collections::HashSet<i64>> {
    if season_ids.is_empty() {
        return Ok(std::collections::HashSet::new());
    }

    #[derive(FromQueryResult)]
    struct SeasonId {
        parent_id: i64,
    }

    Ok(media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Episode))
        .filter(media_items::Column::ParentId.is_in(season_ids.iter().copied()))
        .select_only()
        .column(media_items::Column::ParentId)
        .distinct()
        .into_model::<SeasonId>()
        .all(orm())
        .await?
        .into_iter()
        .map(|row| row.parent_id)
        .collect())
}

/// Count the total expected downloadable episode files for a show.
///
/// Only processable seasons (not unreleased/ongoing, not specials, is_requested) are counted.
/// For continuing shows the last season is excluded (still airing).
///
/// Executes as a single SQL query.
pub async fn count_expected_files_for_show(show_id: i64) -> Result<i64> {
    let sql = r#"WITH qualifying_seasons AS (
               SELECT
                   id,
                   ROW_NUMBER() OVER (ORDER BY season_number ASC) AS rn
               FROM media_items
               WHERE parent_id = $1
                 AND item_type  = 'season'
                 AND is_requested = true
                 AND is_special   = false
                 AND state NOT IN ('unreleased', 'ongoing')
           ),
           show_info AS (
               SELECT COALESCE(show_status = 'continuing', false) AS is_continuing
               FROM media_items
               WHERE id = $1 AND item_type = 'show'
           ),
           season_cap AS (
               SELECT CASE
                   WHEN (SELECT is_continuing FROM show_info)
                   THEN GREATEST(1, COUNT(*) - 1)
                   ELSE COUNT(*)
               END AS cap
               FROM qualifying_seasons
           )
           SELECT COALESCE(COUNT(e.id), 0) AS count
           FROM qualifying_seasons qs
           JOIN media_items e ON e.parent_id = qs.id AND e.item_type = 'episode'
           WHERE qs.rn <= COALESCE((SELECT cap FROM season_cap), 0)"#;
    let row = orm()
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            [show_id.into()],
        ))
        .await?;
    match row {
        Some(row) => Ok(row.try_get::<i64>("", "count")?),
        None => Ok(0),
    }
}

/// Return true if `item_id` is equal to `target_id` or is a descendant of it
/// (i.e. following parent_id links from `item_id` eventually reaches `target_id`).
///
/// Uses a recursive CTE — one query regardless of hierarchy depth.
pub async fn is_item_descendant_of(item_id: i64, target_id: i64) -> Result<bool> {
    let sql = r#"WITH RECURSIVE ancestors AS (
               SELECT id, parent_id FROM media_items WHERE id = $1
               UNION ALL
               SELECT m.id, m.parent_id
               FROM media_items m
               INNER JOIN ancestors a ON m.id = a.parent_id
           )
           SELECT EXISTS(SELECT 1 FROM ancestors WHERE id = $2) AS exists"#;
    let row = orm()
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            [item_id.into(), target_id.into()],
        ))
        .await?;
    match row {
        Some(row) => Ok(row.try_get::<bool>("", "exists")?),
        None => Ok(false),
    }
}

pub async fn list_episodes(season_id: i64) -> Result<Vec<MediaItem>> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ItemType.eq(MediaItemType::Episode))
        .filter(media_items::Column::ParentId.eq(season_id))
        .order_by_asc(media_items::Column::EpisodeNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?)
}

pub async fn get_media_item_hierarchy(id: i64) -> Result<Option<MediaItemHierarchy>> {
    // `item.*` is followed by explicit `::text` aliases for every PG enum column
    // so the nested `MediaItem` projection (and the resolved_show enum) decode
    // through DeriveActiveEnum's text path. resolved_show_content_rating is the
    // only enum among the resolved_* columns.
    let sql = r#"SELECT
               item.*,
               item.content_rating::text AS content_rating,
               item.state::text          AS state,
               item.item_type::text      AS item_type,
               item.show_status::text    AS show_status,
               season.id AS resolved_season_id,
               season.season_number AS resolved_season_number,
               show_item.id AS resolved_show_id,
               show_item.title AS resolved_show_title,
               show_item.imdb_id AS resolved_show_imdb_id,
               show_item.tvdb_id AS resolved_show_tvdb_id,
               show_item.year AS resolved_show_year,
               show_item.aliases AS resolved_show_aliases,
               show_item.genres AS resolved_show_genres,
               show_item.network AS resolved_show_network,
               show_item.rating AS resolved_show_rating,
               show_item.content_rating::text AS resolved_show_content_rating,
               show_item.language AS resolved_show_language,
               show_item.country AS resolved_show_country,
               show_item.is_anime AS resolved_show_is_anime
           FROM media_items item
           LEFT JOIN media_items season
             ON (
                    (item.item_type = 'episode' AND item.parent_id = season.id AND season.item_type = 'season')
                 OR (item.item_type = 'season' AND item.id = season.id)
                )
           LEFT JOIN media_items show_item
             ON (
                    (item.item_type = 'show' AND item.id = show_item.id)
                 OR (item.item_type = 'season' AND item.parent_id = show_item.id AND show_item.item_type = 'show')
                 OR (item.item_type = 'episode' AND season.parent_id = show_item.id AND show_item.item_type = 'show')
                )
           WHERE item.id = $1"#;
    Ok(
        MediaItemHierarchy::find_by_statement(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            [id.into()],
        ))
        .one(orm())
        .await?,
    )
}

pub async fn create_season(
    show_id: i64,
    number: i32,
    title: Option<&str>,
    tvdb_id: Option<&str>,
    is_special: bool,
    item_request_id: Option<i64>,
    is_requested: bool,
) -> Result<MediaItem> {
    let now = Utc::now();
    let default_title = format!("Season {number:02}");
    let title_str = title.unwrap_or(&default_title);
    // INSERT … ON CONFLICT (parent_id, season_number) WHERE item_type = 'season'
    // DO UPDATE … RETURNING *. The partial-index conflict target and the
    // RETURNING-with-enums make this clearest as a raw statement (enum columns
    // cast to ::text for the MediaItem projection).
    let sql = r#"INSERT INTO media_items (title, tvdb_id, item_type, state, season_number, is_special, parent_id, is_requested, created_at, item_request_id)
           VALUES ($1, $2, 'season', 'indexed', $3, $4, $5, $6, $7, $8)
           ON CONFLICT (parent_id, season_number) WHERE item_type = 'season'
           DO UPDATE SET
               title        = EXCLUDED.title,
               tvdb_id      = COALESCE(EXCLUDED.tvdb_id, media_items.tvdb_id),
               is_requested = EXCLUDED.is_requested OR media_items.is_requested,
               updated_at   = NOW()
           RETURNING media_items.*,
               media_items.content_rating::text AS content_rating,
               media_items.state::text          AS state,
               media_items.item_type::text      AS item_type,
               media_items.show_status::text    AS show_status"#;
    let item = MediaItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        [
            title_str.into(),
            tvdb_id.into(),
            number.into(),
            is_special.into(),
            show_id.into(),
            is_requested.into(),
            now.into(),
            item_request_id.into(),
        ],
    ))
    .one(orm())
    .await?
    .ok_or_else(|| anyhow::anyhow!("create_season upsert returned no row"))?;
    super::state::recompute(&[item.id]).await?;
    Ok(item)
}

/// A known-past/-present air date is the only case that's actually ready to
/// scrape. A future date, and an entirely unknown one (a TVDB "TBA" stub with
/// no title or air date yet), both mean the same thing here: there's nothing
/// real to search for yet. Treating "unknown" as "already aired" used to send
/// these straight into the scrape/retry pipeline, where they'd burn through
/// attempts against placeholder metadata until they landed on `Failed`.
/// `Unreleased` instead puts them on the reindex scheduler
/// (`next_reindex_at`'s `unknown_air_date_offset_days` fallback for a `None`
/// date), which just re-checks the metadata periodically until a real date
/// appears; `create_episode`'s ON CONFLICT branch already flips it to
/// `Indexed` itself once that happens.
pub fn episode_state_for_air_date(
    aired_at_utc: Option<chrono::DateTime<Utc>>,
    now: chrono::DateTime<Utc>,
) -> MediaItemState {
    match aired_at_utc {
        Some(dt) if dt <= now => MediaItemState::Indexed,
        _ => MediaItemState::Unreleased,
    }
}

pub async fn create_episode(
    season_id: i64,
    number: i32,
    title: Option<&str>,
    tvdb_id: Option<&str>,
    aired_at: Option<chrono::NaiveDate>,
    aired_at_utc: Option<chrono::DateTime<Utc>>,
    runtime: Option<i32>,
    absolute_number: Option<i32>,
    item_request_id: Option<i64>,
    is_requested: bool,
    season_number: Option<i32>,
    scene: Option<(i32, i32)>,
) -> Result<MediaItem> {
    let now = Utc::now();
    let default_title = format!("Episode {number:02}");
    let title_str = title.unwrap_or(&default_title);
    let state = episode_state_for_air_date(
        aired_at_utc.or_else(|| {
            aired_at.map(|d| d.and_hms_opt(0, 0, 0).expect("midnight is valid").and_utc())
        }),
        now,
    );
    let state_text = match state {
        MediaItemState::Unreleased => "unreleased",
        _ => "indexed",
    };
    // INSERT … ON CONFLICT (parent_id, episode_number) WHERE item_type =
    // 'episode' DO UPDATE … RETURNING *. Raw statement for the partial-index
    // conflict target and the enum-bearing RETURNING. The bound state is passed
    // as text and cast to media_item_state in the VALUES clause.
    let sql = r#"INSERT INTO media_items (title, tvdb_id, item_type, state, episode_number, absolute_number, runtime, parent_id, aired_at, aired_at_utc, is_requested, season_number, created_at, item_request_id, scene_season_number, scene_episode_number)
           VALUES ($1, $2, 'episode',
                   -- An episode (re)created under a paused season starts paused, so
                   -- pausing a season holds even if its episodes were removed and a
                   -- metadata refresh brings them back.
                   CASE WHEN (SELECT state FROM media_items WHERE id = $7) = 'paused'
                        THEN 'paused'::media_item_state ELSE $3::media_item_state END,
                   $4, $5, $6, $7, $8, $13, $9, $10, $11, $12, $14, $15)
           ON CONFLICT (parent_id, episode_number) WHERE item_type = 'episode'
           DO UPDATE SET
               title           = EXCLUDED.title,
               tvdb_id         = COALESCE(EXCLUDED.tvdb_id, media_items.tvdb_id),
               aired_at        = COALESCE(EXCLUDED.aired_at, media_items.aired_at),
               aired_at_utc    = COALESCE(EXCLUDED.aired_at_utc, media_items.aired_at_utc),
               runtime         = COALESCE(EXCLUDED.runtime, media_items.runtime),
               absolute_number = COALESCE(EXCLUDED.absolute_number, media_items.absolute_number),
               season_number   = COALESCE(EXCLUDED.season_number, media_items.season_number),
               scene_season_number  = COALESCE(EXCLUDED.scene_season_number, media_items.scene_season_number),
               scene_episode_number = COALESCE(EXCLUDED.scene_episode_number, media_items.scene_episode_number),
               is_requested    = EXCLUDED.is_requested OR media_items.is_requested,
               -- Transition unreleased episodes that have since aired, preferring precise UTC time.
               -- `date::timestamptz` interprets midnight in the session's TimeZone, not UTC — explicit
               -- `::timestamp AT TIME ZONE 'UTC'` anchors it regardless of session config.
               state = CASE
                   WHEN media_items.state = 'unreleased'
                    AND COALESCE(EXCLUDED.aired_at_utc, EXCLUDED.aired_at::timestamp AT TIME ZONE 'UTC') IS NOT NULL
                    AND COALESCE(EXCLUDED.aired_at_utc, EXCLUDED.aired_at::timestamp AT TIME ZONE 'UTC') <= NOW()
                   THEN 'indexed'::media_item_state
                   ELSE media_items.state
               END,
               updated_at = NOW()
           RETURNING media_items.*,
               media_items.content_rating::text AS content_rating,
               media_items.state::text          AS state,
               media_items.item_type::text      AS item_type,
               media_items.show_status::text    AS show_status"#;
    let item = MediaItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        [
            title_str.into(),
            tvdb_id.into(),
            state_text.into(),
            number.into(),
            absolute_number.into(),
            runtime.into(),
            season_id.into(),
            aired_at.into(),
            is_requested.into(),
            season_number.into(),
            now.into(),
            item_request_id.into(),
            aired_at_utc.into(),
            scene.map(|(s, _)| s).into(),
            scene.map(|(_, e)| e).into(),
        ],
    ))
    .one(orm())
    .await?
    .ok_or_else(|| anyhow::anyhow!("create_episode upsert returned no row"))?;
    super::state::recompute(&[item.id]).await?;
    Ok(item)
}

/// Fetch incomplete (indexed/scraped/ongoing) episodes for a season.
pub async fn get_incomplete_episodes_for_season(season_id: i64) -> Result<Vec<MediaItem>> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ParentId.eq(season_id))
        .filter(media_items::Column::ItemType.eq(MediaItemType::Episode))
        .filter(media_items::Column::State.is_in([
            MediaItemState::Indexed,
            MediaItemState::Scraped,
            MediaItemState::Ongoing,
        ]))
        .order_by_asc(media_items::Column::EpisodeNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?)
}

/// Fetch all requested seasons for a show, with no state or special filtering.
pub async fn get_all_requested_seasons_for_show(show_id: i64) -> Result<Vec<MediaItem>> {
    Ok(media_items::Entity::find()
        .filter(media_items::Column::ParentId.eq(show_id))
        .filter(media_items::Column::ItemType.eq(MediaItemType::Season))
        .filter(media_items::Column::IsRequested.eq(true))
        .order_by_asc(media_items::Column::SeasonNumber)
        .into_model::<MediaItem>()
        .all(orm())
        .await?)
}

/// Mark specific seasons of a show as requested and return their indexed episodes.
pub async fn mark_seasons_requested_and_get_episodes(
    show_id: i64,
    season_numbers: &[i32],
) -> Result<Vec<MediaItem>> {
    let db = orm();
    media_items::Entity::update_many()
        .col_expr(
            media_items::Column::IsRequested,
            sea_orm::sea_query::Expr::value(true),
        )
        .col_expr(
            media_items::Column::UpdatedAt,
            sea_orm::sea_query::Expr::cust("NOW()"),
        )
        .filter(media_items::Column::ParentId.eq(show_id))
        .filter(media_items::Column::ItemType.eq(MediaItemType::Season))
        .filter(media_items::Column::SeasonNumber.is_in(season_numbers.iter().copied()))
        .exec(db)
        .await?;

    // Correlated `parent_id IN (SELECT ... season_number = ANY($2))` subquery —
    // keep raw.
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"UPDATE media_items
           SET is_requested = true, updated_at = NOW()
           WHERE parent_id IN (
               SELECT id FROM media_items
               WHERE parent_id = $1
                 AND item_type = 'season'
                 AND season_number = ANY($2)
           )
             AND item_type = 'episode'"#,
        [show_id.into(), season_numbers.to_vec().into()],
    ))
    .await?;

    // Only the show is recomputed: its rollup filters seasons by is_requested,
    // but episode is_requested feeds no rollup, so episodes need no recompute.
    super::state::recompute(&[show_id]).await?;

    // Correlated `parent_id IN (SELECT ... season_number = ANY($2))` subquery,
    // enum columns cast to ::text for the MediaItem projection — keep raw.
    let sql = r#"SELECT media_items.*,
                  media_items.content_rating::text AS content_rating,
                  media_items.state::text          AS state,
                  media_items.item_type::text      AS item_type,
                  media_items.show_status::text    AS show_status
           FROM media_items
           WHERE parent_id IN (
               SELECT id FROM media_items
               WHERE parent_id = $1
                 AND item_type = 'season'
                 AND season_number = ANY($2)
           )
             AND item_type = 'episode'
             AND state = 'indexed'"#;
    Ok(MediaItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        [show_id.into(), season_numbers.to_vec().into()],
    ))
    .all(db)
    .await?)
}

/// The database labels of `items`, for binding as a text array.
fn enum_labels<E: Into<sea_orm::Value> + Copy>(items: &[E]) -> Vec<String> {
    items
        .iter()
        .filter_map(|e| match (*e).into() {
            sea_orm::Value::String(s) => s,
            _ => None,
        })
        .collect()
}

/// Build the dynamic WHERE fragment shared by the list/count queries, with
/// its bound values in placeholder order.
fn item_filters(
    types: Option<&[MediaItemType]>,
    search: Option<&str>,
    states: Option<&[MediaItemState]>,
) -> (String, Vec<sea_orm::Value>) {
    let mut sql = String::new();
    let mut values: Vec<sea_orm::Value> = Vec::new();

    if let Some(t) = types
        && !t.is_empty()
    {
        values.push(enum_labels(t).into());
        sql.push_str(&format!(
            " AND media_items.item_type = ANY(${}::media_item_type[])",
            values.len()
        ));
    }
    if let Some(s) = states
        && !s.is_empty()
    {
        values.push(enum_labels(s).into());
        let arr = format!("${}::media_item_state[]", values.len());
        sql.push_str(&format!(
            " AND (media_items.state = ANY({arr}) \
               OR (media_items.item_type = 'show' AND (EXISTS (\
                 SELECT 1 FROM media_items child_season \
                 WHERE child_season.item_type = 'season' \
                   AND child_season.parent_id = media_items.id \
                   AND child_season.is_requested = true \
                   AND child_season.state = ANY({arr})) \
               OR EXISTS (\
                 SELECT 1 FROM media_items child_episode \
                 JOIN media_items episode_season ON episode_season.id = child_episode.parent_id \
                 WHERE child_episode.item_type = 'episode' \
                   AND episode_season.item_type = 'season' \
                   AND episode_season.parent_id = media_items.id \
                   AND child_episode.is_requested = true \
                   AND child_episode.state = ANY({arr})))))"
        ));
    }
    if let Some(q) = search
        && !q.is_empty()
    {
        values.push(format!("%{}%", q.to_lowercase()).into());
        sql.push_str(&format!(
            " AND LOWER(media_items.title) LIKE ${}",
            values.len()
        ));
    }
    (sql, values)
}

/// The `sort` that orders items by their most recent download, newest first.
/// Unlike the other sorts it also narrows the list: an item with nothing
/// downloaded has no place in it.
pub const SORT_DOWNLOADED_DESC: &str = "downloaded_desc";

/// Each item's newest media file, keyed by item id. A file counts for the item
/// it belongs to and for that item's parent and grandparent, so an episode's
/// download also dates its season and its show — the show is what a "recently
/// downloaded" row shows.
const LATEST_DOWNLOADS: &str = "SELECT ancestor.id AS item_id, MAX(fe.created_at) AS downloaded_at \
     FROM filesystem_entries fe \
     JOIN media_items fe_item ON fe_item.id = fe.media_item_id \
     LEFT JOIN media_items fe_parent ON fe_parent.id = fe_item.parent_id \
     CROSS JOIN LATERAL (VALUES (fe_item.id), (fe_item.parent_id), (fe_parent.parent_id)) \
       AS ancestor(id) \
     WHERE fe.entry_type = 'media' AND ancestor.id IS NOT NULL \
     GROUP BY ancestor.id";

/// The join that restricts a list/count query to downloaded items, or nothing.
fn downloads_join(downloaded_only: bool) -> String {
    if downloaded_only {
        format!(" JOIN ({LATEST_DOWNLOADS}) downloads ON downloads.item_id = media_items.id")
    } else {
        String::new()
    }
}

/// Rollup of downloaded media bytes per item: a file counts for its own item
/// (movie or episode), its parent (season), and its grandparent (show), so
/// sorting by `size_desc` / `size_asc` ranks movies and full shows on the same
/// total-bytes-on-disk footing. Uses `UNION ALL` instead of `LATERAL VALUES` so
/// Postgres estimates rows accurately and picks a hash join.
const ITEM_SIZES_CTE: &str = "WITH item_sizes AS ( \
     SELECT item_id, \
            NULLIF(SUM(file_size), 0)::bigint AS total_bytes, \
            COUNT(*)::bigint AS media_entry_count, \
            COUNT(*) FILTER (WHERE pin_state = 'pinned')::bigint AS pinned_count, \
            COUNT(*) FILTER (WHERE pin_state IN ('queued', 'pinning'))::bigint AS pinning_count, \
            COALESCE(SUM(CASE WHEN pin_state = 'pinned' THEN file_size WHEN pin_state = 'pinning' THEN pinned_bytes ELSE 0 END), 0)::bigint AS pinned_bytes, \
            STRING_AGG(DISTINCT provider_label, ', ' ORDER BY provider_label) AS source_providers \
     FROM ( \
         SELECT fe.media_item_id AS item_id, fe.file_size, fe.pin_state, fe.pinned_bytes, \
                NULLIF(TRIM(COALESCE(NULLIF(fe.provider, ''), fe.plugin)), '') AS provider_label \
         FROM filesystem_entries fe \
         WHERE fe.entry_type = 'media' \
         UNION ALL \
         SELECT fe_item.parent_id AS item_id, fe.file_size, fe.pin_state, fe.pinned_bytes, \
                NULLIF(TRIM(COALESCE(NULLIF(fe.provider, ''), fe.plugin)), '') AS provider_label \
         FROM filesystem_entries fe \
         JOIN media_items fe_item ON fe_item.id = fe.media_item_id \
         WHERE fe.entry_type = 'media' AND fe_item.parent_id IS NOT NULL \
         UNION ALL \
         SELECT fe_parent.parent_id AS item_id, fe.file_size, fe.pin_state, fe.pinned_bytes, \
                NULLIF(TRIM(COALESCE(NULLIF(fe.provider, ''), fe.plugin)), '') AS provider_label \
         FROM filesystem_entries fe \
         JOIN media_items fe_item ON fe_item.id = fe.media_item_id \
         JOIN media_items fe_parent ON fe_parent.id = fe_item.parent_id \
         WHERE fe.entry_type = 'media' AND fe_parent.parent_id IS NOT NULL \
     ) agg \
     GROUP BY item_id \
 ) ";

fn pin_filter_clause(pin_filter: Option<&str>) -> &'static str {
    match pin_filter {
        Some("pinned") => {
            " AND (COALESCE(item_sizes.pinned_count, 0) > 0 OR COALESCE(item_sizes.pinning_count, 0) > 0)"
        }
        Some("virtual") => {
            " AND COALESCE(item_sizes.media_entry_count, 0) > 0 AND COALESCE(item_sizes.pinned_count, 0) = 0 AND COALESCE(item_sizes.pinning_count, 0) = 0"
        }
        _ => "",
    }
}

fn item_sort_order(sort: Option<&str>) -> &'static str {
    match sort {
        Some("date_asc") => "ORDER BY media_items.created_at ASC NULLS LAST, media_items.id ASC",
        Some("title_asc") => {
            "ORDER BY LOWER(media_items.title) ASC, media_items.title ASC, media_items.id ASC"
        }
        Some("title_desc") => {
            "ORDER BY LOWER(media_items.title) DESC, media_items.title DESC, media_items.id DESC"
        }
        Some("released_asc") => "ORDER BY media_items.aired_at ASC NULLS LAST, media_items.id ASC",
        Some("released_desc") => {
            "ORDER BY media_items.aired_at DESC NULLS LAST, media_items.id DESC"
        }
        Some("size_asc") => "ORDER BY item_sizes.total_bytes ASC NULLS LAST, media_items.id ASC",
        Some("size_desc") => "ORDER BY item_sizes.total_bytes DESC NULLS LAST, media_items.id DESC",
        // Tie-broken on id so paging is stable when one batch lands together.
        Some(SORT_DOWNLOADED_DESC) => "ORDER BY downloads.downloaded_at DESC, media_items.id DESC",
        _ => "ORDER BY media_items.created_at DESC NULLS LAST, media_items.id DESC",
    }
}

pub async fn list_items_paginated(
    page: i64,
    limit: i64,
    sort: Option<String>,
    types: Option<Vec<MediaItemType>>,
    search: Option<String>,
    states: Option<Vec<MediaItemState>>,
    pin_filter: Option<String>,
) -> Result<Vec<MediaItemListRow>> {
    // Disambiguated because `sea_orm::ExprTrait` (in scope for the query
    // builders below) also provides a `max`, making the bare method call
    // ambiguous on an integer.
    let page = Ord::max(page, 1);
    let limit = limit.clamp(1, 200);
    let offset = (page - 1) * limit;
    let (filters, values) = item_filters(types.as_deref(), search.as_deref(), states.as_deref());
    let pin_clause = pin_filter_clause(pin_filter.as_deref());

    let downloads = downloads_join(sort.as_deref() == Some(SORT_DOWNLOADED_DESC));
    let order = item_sort_order(sort.as_deref());
    // `limit`/`offset` are clamped integers (not user text); inlining them is safe.
    // Enum columns on `media_items.*` are re-aliased as ::text so the nested
    // MediaItem projection decodes under FromQueryResult.
    let sql = format!(
        "{ITEM_SIZES_CTE}\
         SELECT media_items.*, \
                media_items.content_rating::text AS content_rating, \
                media_items.state::text          AS state, \
                media_items.item_type::text      AS item_type, \
                media_items.show_status::text    AS show_status, \
                resolved_show.id AS show_id, \
                resolved_show.title AS show_title, \
                resolved_show.tmdb_id AS show_tmdb_id, \
                resolved_show.tvdb_id AS show_tvdb_id, \
                resolved_show.poster_path AS show_poster_path, \
                item_sizes.total_bytes AS file_size_bytes, \
                CASE \
                    WHEN COALESCE(item_sizes.pinning_count, 0) > 0 THEN 'pinning' \
                    WHEN COALESCE(item_sizes.pinned_count, 0) > 0 \
                         AND item_sizes.pinned_count >= item_sizes.media_entry_count THEN 'pinned' \
                    WHEN COALESCE(item_sizes.pinned_count, 0) > 0 THEN 'partial' \
                    ELSE 'unpinned' \
                END AS pin_state, \
                COALESCE(item_sizes.pinned_count, 0)::bigint AS pinned_count, \
                COALESCE(item_sizes.media_entry_count, 0)::bigint AS media_entry_count, \
                COALESCE(item_sizes.pinned_bytes, 0)::bigint AS pinned_bytes, \
                item_sizes.source_providers AS source_providers \
         FROM media_items \
         LEFT JOIN item_sizes ON item_sizes.item_id = media_items.id \
         LEFT JOIN media_items parent_season \
           ON media_items.item_type = 'episode' \
          AND parent_season.id = media_items.parent_id \
          AND parent_season.item_type = 'season' \
         LEFT JOIN media_items resolved_show \
           ON (media_items.item_type = 'show' AND resolved_show.id = media_items.id) \
           OR (media_items.item_type = 'season' AND resolved_show.id = media_items.parent_id) \
           OR (media_items.item_type = 'episode' AND resolved_show.id = parent_season.parent_id)\
         {downloads} \
         WHERE 1=1{filters}{pin_clause} {order} LIMIT {limit} OFFSET {offset}"
    );
    Ok(
        MediaItemListRow::find_by_statement(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            values,
        ))
        .all(orm())
        .await?,
    )
}

/// The most ids [`list_item_ids_filtered`] returns, so one request can't ask for
/// an unbounded list. Far above any realistic library page selection.
pub const MAX_ITEM_IDS: i64 = 50_000;

/// The id of every item [`list_items_paginated`] would list across all its
/// pages for these filters — what "select all N matching" in the library needs
/// before it hands the ids to reset/retry/pause/remove. Capped at
/// [`MAX_ITEM_IDS`]; compare its length to [`count_items_filtered`] to tell.
pub async fn list_item_ids_filtered(
    types: Option<Vec<MediaItemType>>,
    search: Option<String>,
    states: Option<Vec<MediaItemState>>,
    pin_filter: Option<String>,
) -> Result<Vec<i64>> {
    #[derive(FromQueryResult)]
    struct IdRow {
        id: i64,
    }
    let (filters, values) = item_filters(types.as_deref(), search.as_deref(), states.as_deref());
    let pin_clause = pin_filter_clause(pin_filter.as_deref());
    let (cte, join) = if pin_clause.is_empty() {
        ("", "")
    } else {
        (
            ITEM_SIZES_CTE,
            " LEFT JOIN item_sizes ON item_sizes.item_id = media_items.id",
        )
    };
    let sql = format!(
        "{cte}SELECT media_items.id AS id FROM media_items{join} WHERE 1=1{filters}{pin_clause} \
         ORDER BY media_items.id LIMIT {MAX_ITEM_IDS}"
    );
    Ok(IdRow::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        values,
    ))
    .all(orm())
    .await?
    .into_iter()
    .map(|row| row.id)
    .collect())
}

pub async fn count_items_filtered(
    types: Option<Vec<MediaItemType>>,
    search: Option<String>,
    states: Option<Vec<MediaItemState>>,
    downloaded_only: bool,
    pin_filter: Option<String>,
) -> Result<i64> {
    let (filters, values) = item_filters(types.as_deref(), search.as_deref(), states.as_deref());
    let downloads = downloads_join(downloaded_only);
    let pin_clause = pin_filter_clause(pin_filter.as_deref());
    let (cte, join) = if pin_clause.is_empty() {
        ("", "")
    } else {
        (
            ITEM_SIZES_CTE,
            " LEFT JOIN item_sizes ON item_sizes.item_id = media_items.id",
        )
    };
    let sql = format!(
        "{cte}SELECT COUNT(*) AS count FROM media_items{join}{downloads} WHERE 1=1{filters}{pin_clause}"
    );
    let row = orm()
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            values,
        ))
        .await?;
    match row {
        Some(row) => Ok(row.try_get::<i64>("", "count")?),
        None => Ok(0),
    }
}

#[cfg(test)]
mod tests {
    use super::item_sort_order;

    #[test]
    fn item_sort_order_maps_all_library_sorts() {
        assert!(
            item_sort_order(Some("size_desc")).contains("item_sizes.total_bytes DESC NULLS LAST")
        );
        assert!(
            item_sort_order(Some("size_asc")).contains("item_sizes.total_bytes ASC NULLS LAST")
        );
        assert!(
            item_sort_order(Some("released_desc")).contains("media_items.aired_at DESC NULLS LAST")
        );
        assert!(
            item_sort_order(Some("released_asc")).contains("media_items.aired_at ASC NULLS LAST")
        );
        assert!(
            item_sort_order(Some("date_asc")).contains("media_items.created_at ASC NULLS LAST")
        );
        assert!(item_sort_order(Some("title_asc")).contains("LOWER(media_items.title) ASC"));
        assert!(item_sort_order(Some("title_desc")).contains("LOWER(media_items.title) DESC"));
        assert!(item_sort_order(None).contains("media_items.created_at DESC NULLS LAST"));
    }
}
