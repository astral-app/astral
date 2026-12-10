import { migrate } from 'drizzle-orm/postgres-js/migrator';
import { drizzle } from 'drizzle-orm/postgres-js';
import { join } from 'node:path';
import postgres from 'postgres';

import { relations } from '~/server/db/schema';

export const MIGRATIONS_FOLDER = join(import.meta.dirname, '..', '..', '..', 'drizzle');

function open(client: postgres.Sql) {
	return drizzle({ client, relations });
}

export type Database = ReturnType<typeof open>;

/**
 * @description Opens the app's Postgres pool. Prepared statements are off for pgbouncer's transaction mode.
 * @param url The connection string, `DATABASE_URL`.
 * @returns The database.
 */
export function createDatabase(url: string): Database {
	return open(postgres(url, { prepare: false, onnotice: () => {} }));
}

/**
 * @description Applies every pending migration from `apps/web/drizzle` over a connection of its own.
 * @param url The direct (not pgbouncer) connection string, `DATABASE_DIRECT_URL`.
 */
export async function migrateDatabase(url: string): Promise<void> {
	const client = postgres(url, { max: 1, onnotice: () => {} });

	try {
		await migrate(drizzle({ client }), { migrationsFolder: MIGRATIONS_FOLDER });
	} finally {
		await client.end();
	}
}
