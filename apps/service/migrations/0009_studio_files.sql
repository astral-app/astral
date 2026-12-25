CREATE TABLE IF NOT EXISTS studio_files (account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, hash TEXT NOT NULL, size INTEGER NOT NULL, used_at INTEGER NOT NULL, PRIMARY KEY (account_id, hash));
CREATE INDEX IF NOT EXISTS studio_files_by_use ON studio_files (used_at);
CREATE TABLE IF NOT EXISTS studio_shares (id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, document TEXT NOT NULL, files TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS studio_shares_by_account ON studio_shares (account_id);
CREATE INDEX IF NOT EXISTS studio_shares_by_expiry ON studio_shares (expires_at);
