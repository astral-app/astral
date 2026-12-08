CREATE TABLE IF NOT EXISTS accounts (id TEXT PRIMARY KEY, name TEXT NOT NULL, image TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (token_hash TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, created_at INTEGER NOT NULL, used_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS sessions_by_account ON sessions (account_id);
CREATE INDEX IF NOT EXISTS sessions_by_use ON sessions (used_at);
CREATE TABLE IF NOT EXISTS sync_documents (account_id TEXT PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE, revision INTEGER NOT NULL, document TEXT NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS playground_workspaces (account_id TEXT PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE, state TEXT NOT NULL, updated_at INTEGER NOT NULL);
