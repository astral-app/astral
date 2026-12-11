import { createFileRoute } from '@tanstack/solid-router';

import { deleteSyncDocument, getSyncState, saveSyncDocument } from '~/server/sync-documents';
import { ApiError, endpoint, readJson, requireUser } from '~/server/api';
import { type JsonValue, stripSyncDocument } from '~/server/sync';

const MAX_BODY_BYTES = 2 * 1024 * 1024;

export const Route = createFileRoute('/api/v1/sync')({
	server: {
		handlers: {
			GET: endpoint(async (app, request) =>
				getSyncState(app, (await requireUser(app, request)).id),
			),
			PUT: endpoint(async (app, request) => {
				const user = await requireUser(app, request);
				const body = await readJson(
					request,
					MAX_BODY_BYTES,
					new ApiError('sync_document_too_large', 'The Sync document is too large.'),
				);
				const { revision, document } = (body ?? {}) as {
					revision?: JsonValue;
					document?: JsonValue;
				};

				if (
					!Number.isSafeInteger(revision) ||
					(revision as number) < 0 ||
					typeof document !== 'object'
				) {
					throw new ApiError('invalid_request', 'Not a Sync document.');
				}

				return saveSyncDocument(
					app,
					user.id,
					revision as number,
					stripSyncDocument(document),
				);
			}),
			DELETE: endpoint(async (app, request) => ({
				deleted: await deleteSyncDocument(app, (await requireUser(app, request)).id),
			})),
		},
	},
});
