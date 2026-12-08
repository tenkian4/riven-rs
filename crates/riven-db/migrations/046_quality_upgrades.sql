-- Quality upgrades: a profile can name a resolution it wants files to reach
-- ("720p", "1080p", "2160p"). Recently released items whose file for that profile
-- is below it keep being searched for a better release. NULL = never upgrade.
ALTER TABLE ranking_profiles
    ADD COLUMN IF NOT EXISTS upgrade_cutoff TEXT;

-- When the upgrade search last looked at an item, so each is rechecked at most
-- once per interval instead of on every pass.
ALTER TABLE media_items
    ADD COLUMN IF NOT EXISTS last_upgrade_check_at TIMESTAMPTZ;
