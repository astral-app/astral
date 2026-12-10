import { and, eq } from 'drizzle-orm';

import { emptySyncDocument, type SyncDocument, type SyncState } from '~/server/sync';
import { syncDocument } from '~/server/db/schema';
import { ApiError } from '~/server/api';
import type { App } from '~/server/app';

function toState(row: typeof syncDocument.$inferSelect): SyncState {
	return {
		revision: row.revision,
		updatedAt: row.updatedAt.toISOString(),
		document: row.document,
	};
}

/**
 * @description Reads a user's Sync document.
 * @param app The app.
 * @param userId The owner.
 * @returns The stored state, or revision `0` with an empty document when nothing is stored.
 */
export async function getSyncState(app: App, userId: string): Promise<SyncState> {
	const [row] = await app.db.select().from(syncDocument).where(eq(syncDocument.userId, userId));

	return row ? toState(row) : { revision: 0, updatedAt: null, document: emptySyncDocument() };
}

/**
 * @description Saves a user's Sync document if it was merged against the stored revision.
 * @param app The app.
 * @param userId The owner.
 * @param revision The revision the document was merged against; `0` when nothing was stored.
 * @param document The stripped document.
 * @returns The new state. Throws `sync_conflict` when another save landed first.
 */
export async function saveSyncDocument(
	app: App,
	userId: string,
	revision: number,
	document: SyncDocument,
): Promise<SyncState> {
	const values = { revision: revision + 1, document, updatedAt: new Date() };

	// Both statements only write when the stored revision still matches, so a lost race writes nothing.
	const [row] =
		revision === 0
			? await app.db
					.insert(syncDocument)
					.values({ userId, ...values })
					.onConflictDoNothing()
					.returning()
			: await app.db
					.update(syncDocument)
					.set(values)
					.where(
						and(eq(syncDocument.userId, userId), eq(syncDocument.revision, revision)),
					)
					.returning();

	if (!row) {
		throw new ApiError('sync_conflict', 'The Sync document changed. Sync again.');
	}

	return toState(row);
}

/**
 * @description Deletes a user's Sync document.
 * @param app The app.
 * @param userId The owner.
 * @returns Whether there was a document to delete.
 */
export async function deleteSyncDocument(app: App, userId: string): Promise<boolean> {
	const deleted = await app.db
		.delete(syncDocument)
		.where(eq(syncDocument.userId, userId))
		.returning({ userId: syncDocument.userId });

	return deleted.length > 0;
}
