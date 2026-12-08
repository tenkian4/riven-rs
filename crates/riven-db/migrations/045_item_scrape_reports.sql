-- What the last search for an item found, and where candidates were lost, so the
-- "Why wasn't this found?" panel can say more than "nothing". One row per item,
-- overwritten by each search. Written in two steps: the scrapers' answers when
-- they come back, then what survived parsing and ranking.
CREATE TABLE IF NOT EXISTS item_scrape_reports (
    media_item_id         BIGINT      PRIMARY KEY REFERENCES media_items (id) ON DELETE CASCADE,
    scraped_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- Scraper plugins asked, how many never answered (error / rate limit), and
    -- how many answered with at least one release.
    scrapers_asked        INTEGER     NOT NULL,
    scrapers_failed       INTEGER     NOT NULL,
    scrapers_with_results INTEGER     NOT NULL,
    -- Distinct releases returned, how many passed ranking/validation for this
    -- item, and how many of those were new to it.
    candidates            INTEGER     NOT NULL DEFAULT 0,
    accepted              INTEGER     NOT NULL DEFAULT 0,
    new_streams           INTEGER     NOT NULL DEFAULT 0,
    -- False until the parse step has filled in the three counts above.
    parsed                BOOLEAN     NOT NULL DEFAULT FALSE
);
