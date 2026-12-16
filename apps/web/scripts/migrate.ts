import { join } from 'node:path';

import { migrateDatabase } from '~/server/db/database';
import { parseEnv } from '~/server/env';

const env = parseEnv();

// `drizzle` sits next to `scripts` both in apps/web and in the deployed runtime, where this file is bundled.
await migrateDatabase(env.DATABASE_DIRECT_URL, join(import.meta.dirname, '..', 'drizzle'));
console.log(`Migrated ${new URL(env.DATABASE_DIRECT_URL).pathname.slice(1)}.`);
