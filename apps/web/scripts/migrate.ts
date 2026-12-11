import { migrateDatabase } from '~/server/db/database';
import { parseEnv } from '~/server/env';

const env = parseEnv();

await migrateDatabase(env.DATABASE_DIRECT_URL);
console.log(`Migrated ${new URL(env.DATABASE_DIRECT_URL).pathname.slice(1)}.`);
