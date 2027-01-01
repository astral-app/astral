use astral_core::discord::cache;
use astral_core::support::sqlite_api::{self as sqlite, Database};
use astral_world::Row;

const TABLES: [&str; 12] = [
    "users",
    "guilds",
    "channels",
    "members",
    "messages",
    "relationships",
    "user_guild_settings",
    "channel_overwrites",
    "read_states",
    "guild_emojis",
    "guild_stickers",
    "settings",
];

pub struct Store {
    database: Option<Database>,
    replaced: Option<Vec<Row>>,
}

impl Store {
    pub fn open(directory: &str, me: &str) -> Result<Store, String> {
        let folder = format!("{directory}/store/{me}");
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("Failed to create {folder}: {error}"))?;
        let path = format!("{folder}/cache.sqlite");
        let _ = std::fs::remove_file(&path);
        let database = Database::open(&path, sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE)
            .ok_or_else(|| format!("Failed to open {path}"))?;

        for table in TABLES {
            database.execute(&format!(
                "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
            ));
        }

        cache::set_data_directory(directory);
        cache::set_current_user(me);

        Ok(Store {
            database: Some(database),
            replaced: None,
        })
    }

    /// Remembers what every later write replaces, so [`Store::put_back`] can undo them.
    pub fn mark(&mut self) {
        self.replaced = Some(Vec::new());
    }

    /// Puts the store back to how it was when it was marked, and answers whether it had changed.
    pub fn put_back(&mut self) -> bool {
        let Some(mut replaced) = self.replaced.take() else {
            return false;
        };
        replaced.reverse();
        self.write(&replaced);
        self.mark();

        !replaced.is_empty()
    }

    /// Deletes every message from the store, as when Discord draws one it has not written yet.
    pub fn lose_messages(&mut self) {
        let Some(database) = &self.database else {
            return;
        };
        let mut rows = Vec::new();
        let mut statement = database.prepare("SELECT k FROM messages", &[]);

        while statement.step() == sqlite::ROW {
            rows.push(Row {
                table: "messages",
                key: String::from_utf8_lossy(&statement.text(0)).into_owned(),
                value: None,
            });
        }

        drop(statement);
        self.write(&rows);
    }

    fn stored(&self, row: &Row) -> Row {
        let value = self.database.as_ref().and_then(|database| {
            let sql = format!("SELECT v FROM {} WHERE k = ?", row.table);
            let mut statement = database.prepare(&sql, &[row.key.as_bytes()]);

            (statement.step() == sqlite::ROW)
                .then(|| String::from_utf8_lossy(&statement.blob(0)).into_owned())
        });

        Row {
            value,
            ..row.clone()
        }
    }

    pub fn write(&mut self, rows: &[Row]) {
        if self.replaced.is_some() {
            let stored: Vec<Row> = rows.iter().map(|row| self.stored(row)).collect();
            self.replaced.get_or_insert_default().extend(stored);
        }

        let Some(database) = self.database.as_ref().filter(|_| !rows.is_empty()) else {
            return;
        };
        database.execute("BEGIN");

        for row in rows {
            let (sql, values) = match &row.value {
                Some(value) => (
                    format!("INSERT OR REPLACE INTO {} (k, v) VALUES (?, ?)", row.table),
                    vec![row.key.as_bytes(), value.as_bytes()],
                ),
                None => (
                    format!("DELETE FROM {} WHERE k = ?", row.table),
                    vec![row.key.as_bytes()],
                ),
            };
            database.prepare(&sql, &values).step();
        }

        database.execute("COMMIT");
    }
}
