-- When a movie becomes available to stream or buy, as TMDB lists it: the
-- earliest Digital or Physical release date across regions. `aired_at` stays
-- the theatrical date. A movie is searched for long after that date, so the
-- scheduler uses this one to hold or slow its searches until copies exist.
ALTER TABLE media_items
    ADD COLUMN IF NOT EXISTS streaming_at DATE;
