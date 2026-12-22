# Turso instead of SQLite

Tried on 2026-12-22 with `turso` 0.9.0-pre.10, as a way to drop `libsqlite3-sys` from core. SQLite stays.

The test had a SQLite process keep a WAL database open and add rows, the way Discord uses its cache, while Turso ran astral's queries against it.

| what astral needs | Turso |
| --- | --- |
| open Discord's cache while SQLite has it open | `Failed locking file … File is locked by another process` |
| read it once SQLite has closed it, with `json_extract` | works |
| message search's `fts5` table | `no such module: fts5` |
| `ATTACH` the cache next to the search index | refused: experimental, behind a flag |

SQLite and Turso ran in separate processes here; in Discord they would share one. Turso's compatibility notes also list `sqlite3_set_authorizer` as a stub and rule out mixing SQLite and Turso on one file from several processes.

Worth another look once Turso opens a database SQLite is writing and has `fts5`.
