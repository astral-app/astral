CREATE TABLE install_counts (id TEXT PRIMARY KEY, installs INTEGER NOT NULL DEFAULT 0);
CREATE TABLE install_seen (key TEXT PRIMARY KEY, seen_at INTEGER NOT NULL);
CREATE INDEX install_seen_by_time ON install_seen (seen_at);
