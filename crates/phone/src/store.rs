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
        })
    }

    pub fn write(&self, rows: &[Row]) {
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
