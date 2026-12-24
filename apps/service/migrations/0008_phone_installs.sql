CREATE TABLE IF NOT EXISTS phone_installs (account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, kind TEXT NOT NULL, addon_id TEXT NOT NULL, sent_at INTEGER NOT NULL, PRIMARY KEY (account_id, kind, addon_id));
CREATE INDEX IF NOT EXISTS phone_installs_by_time ON phone_installs (sent_at);
