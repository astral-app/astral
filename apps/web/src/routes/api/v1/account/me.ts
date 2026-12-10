import { createFileRoute } from '@tanstack/solid-router';

import { endpoint, requireUser, toCallerProfile } from '~/server/api';

export const Route = createFileRoute('/api/v1/account/me')({
	server: {
		handlers: {
			GET: endpoint(async (app, request) => ({
				user: toCallerProfile(await requireUser(app, request)),
			})),
		},
	},
});
