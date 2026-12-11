CREATE TABLE IF NOT EXISTS reviews (addon_id TEXT NOT NULL, account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, rating INTEGER NOT NULL, body TEXT NOT NULL, updated_at INTEGER NOT NULL, PRIMARY KEY (addon_id, account_id));
CREATE INDEX IF NOT EXISTS reviews_by_addon ON reviews (addon_id, updated_at);
