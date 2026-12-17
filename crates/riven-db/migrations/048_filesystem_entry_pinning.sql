ALTER TABLE filesystem_entries
    ADD COLUMN IF NOT EXISTS pin_state TEXT NOT NULL DEFAULT 'unpinned',
    ADD COLUMN IF NOT EXISTS pinned_path TEXT NULL,
    ADD COLUMN IF NOT EXISTS pinned_bytes BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pinned_at TIMESTAMPTZ NULL,
    ADD COLUMN IF NOT EXISTS pin_error TEXT NULL;

CREATE INDEX IF NOT EXISTS idx_filesystem_entries_pin_state
    ON filesystem_entries (pin_state)
    WHERE pin_state <> 'unpinned';
