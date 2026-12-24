ALTER TABLE reviews ADD COLUMN version TEXT;
ALTER TABLE reviews ADD COLUMN reply TEXT;
ALTER TABLE reviews ADD COLUMN reply_author TEXT;
ALTER TABLE reviews ADD COLUMN reply_at INTEGER;
ALTER TABLE reviews ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
CREATE TABLE IF NOT EXISTS review_reports (addon_id TEXT NOT NULL, account_id TEXT NOT NULL, reporter_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE, reason TEXT NOT NULL, reported_at INTEGER NOT NULL, PRIMARY KEY (addon_id, account_id, reporter_id), FOREIGN KEY (addon_id, account_id) REFERENCES reviews (addon_id, account_id) ON DELETE CASCADE);
