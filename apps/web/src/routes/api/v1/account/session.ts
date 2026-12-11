import { createFileRoute } from '@tanstack/solid-router';

import { endpoint } from '~/server/api';

export const Route = createFileRoute('/api/v1/account/session')({
	server: {
		handlers: {
			// Signing out an unknown or expired session still succeeds: the app forgets its token either way.
			DELETE: endpoint(async (app, request) => {
				await app.auth.api.signOut({ headers: request.headers }).catch(() => {});

				return { signedOut: true };
			}),
		},
	},
});
