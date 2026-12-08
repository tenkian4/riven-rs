-- A readable history of what happened to the library: requests, scrapes,
-- downloads and their failures, shown on the Activity page. Written by a
-- recorder listening to the same events the notifications use.
--
-- No foreign key to media_items on purpose: history should outlive the item, so
-- the title and season/episode numbers are copied in when the row is written.
CREATE TABLE IF NOT EXISTS activity_events (
    id             BIGSERIAL PRIMARY KEY,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    kind           TEXT        NOT NULL,
    media_item_id  BIGINT      NOT NULL,
    item_type      TEXT        NOT NULL,
    title          TEXT        NOT NULL,
    season_number  INTEGER,
    episode_number INTEGER,
    detail         TEXT,
    metadata       JSONB
);

CREATE INDEX IF NOT EXISTS idx_activity_events_created_at
    ON activity_events (created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_activity_events_item
    ON activity_events (media_item_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_activity_events_kind
    ON activity_events (kind, created_at DESC);
