import { createFileRoute } from '@tanstack/solid-router';

import { oauthConfig } from '~/server/discord-sign-in';
import { endpoint } from '~/server/api';

export const Route = createFileRoute('/api/v1/account/oauth')({
	server: { handlers: { GET: endpoint(async (app) => oauthConfig(app.env)) } },
});
