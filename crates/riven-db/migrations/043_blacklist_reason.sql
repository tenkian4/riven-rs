-- Why a release is blacklisted for an item, in words a person can read in the
-- Blacklist page ("Rejected from the file panel", "Usenet health check: ...").
-- Nullable: rows written before this column existed have no recorded reason.
ALTER TABLE media_item_blacklisted_streams
    ADD COLUMN IF NOT EXISTS reason TEXT;
