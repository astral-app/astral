import { createDatabase, type Database } from '~/server/db/database';
import { type Auth, createAuth } from '~/server/auth';
import { type Env, parseEnv } from '~/server/env';

/** Everything a request handler needs. */
export type App = { env: Env; db: Database; auth: Auth };

let app: App | undefined;

/**
 * @description Returns the process-wide app, built on first use so importing a route parses no env and
 * opens no database.
 * @returns The app.
 */
export function getApp(): App {
	if (!app) {
		const env = parseEnv();
		const db = createDatabase(env.DATABASE_URL);

		app = { env, db, auth: createAuth(env, db) };
	}

	return app;
}
