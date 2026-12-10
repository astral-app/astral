import { boolean, index, integer, json, pgTable, text, timestamp } from 'drizzle-orm/pg-core';
import { defineRelations } from 'drizzle-orm';

import type { SyncDocument } from '~/server/sync';

// Precision 3 is a JS `Date`'s, so a value read back equals the stored one exactly.
function timestampMs(name: string) {
	return timestamp(name, { withTimezone: true, precision: 3, mode: 'date' });
}

// The four tables Better Auth reads and writes, under the names it expects.
export const user = pgTable('user', {
	id: text('id').primaryKey(),
	name: text('name').notNull(),
	email: text('email').notNull().unique(),
	emailVerified: boolean('email_verified').default(false).notNull(),
	image: text('image'),
	createdAt: timestampMs('created_at').defaultNow().notNull(),
	updatedAt: timestampMs('updated_at')
		.defaultNow()
		.$onUpdate(() => new Date())
		.notNull(),
});

export const session = pgTable(
	'session',
	{
		id: text('id').primaryKey(),
		expiresAt: timestampMs('expires_at').notNull(),
		token: text('token').notNull().unique(),
		createdAt: timestampMs('created_at').defaultNow().notNull(),
		updatedAt: timestampMs('updated_at')
			.$onUpdate(() => new Date())
			.notNull(),
		ipAddress: text('ip_address'),
		userAgent: text('user_agent'),
		userId: text('user_id')
			.notNull()
			.references(() => user.id, { onDelete: 'cascade' }),
	},
	(table) => [
		index('session_userId_idx').on(table.userId),
		index('session_expiresAt_idx').on(table.expiresAt),
	],
);

export const account = pgTable(
	'account',
	{
		id: text('id').primaryKey(),
		accountId: text('account_id').notNull(),
		providerId: text('provider_id').notNull(),
		userId: text('user_id')
			.notNull()
			.references(() => user.id, { onDelete: 'cascade' }),
		accessToken: text('access_token'),
		refreshToken: text('refresh_token'),
		idToken: text('id_token'),
		accessTokenExpiresAt: timestampMs('access_token_expires_at'),
		refreshTokenExpiresAt: timestampMs('refresh_token_expires_at'),
		scope: text('scope'),
		password: text('password'),
		createdAt: timestampMs('created_at').defaultNow().notNull(),
		updatedAt: timestampMs('updated_at')
			.$onUpdate(() => new Date())
			.notNull(),
	},
	(table) => [index('account_userId_idx').on(table.userId)],
);

export const verification = pgTable(
	'verification',
	{
		id: text('id').primaryKey(),
		identifier: text('identifier').notNull(),
		value: text('value').notNull(),
		expiresAt: timestampMs('expires_at').notNull(),
		createdAt: timestampMs('created_at').defaultNow().notNull(),
		updatedAt: timestampMs('updated_at')
			.defaultNow()
			.$onUpdate(() => new Date())
			.notNull(),
	},
	(table) => [index('verification_identifier_idx').on(table.identifier)],
);

/** A user's Sync document. `revision` grows by one on every save, for optimistic concurrency. */
export const syncDocument = pgTable('sync_document', {
	userId: text('user_id')
		.primaryKey()
		.references(() => user.id, { onDelete: 'cascade' }),
	revision: integer('revision').notNull(),
	document: json('document').$type<SyncDocument>().notNull(),
	updatedAt: timestampMs('updated_at').notNull(),
});

export const tables = { user, session, account, verification, syncDocument };

export const relations = defineRelations(tables, (r) => ({
	user: {
		sessions: r.many.session({ from: r.user.id, to: r.session.userId }),
		accounts: r.many.account({ from: r.user.id, to: r.account.userId }),
	},
	session: { user: r.one.user({ from: r.session.userId, to: r.user.id }) },
	account: { user: r.one.user({ from: r.account.userId, to: r.user.id }) },
}));
