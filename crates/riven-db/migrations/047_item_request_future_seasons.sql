ALTER TABLE item_requests
    ADD COLUMN IF NOT EXISTS include_future_seasons_from INTEGER;
