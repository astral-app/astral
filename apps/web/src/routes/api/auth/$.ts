import { createFileRoute } from '@tanstack/solid-router';

import { getApp } from '~/server/app';

// Better Auth's own routes: web sign-in with Discord (`/api/auth/sign-in/social`) and its callback.
const handler = ({ request }: { request: Request }) => getApp().auth.handler(request);

export const Route = createFileRoute('/api/auth/$')({
	server: { handlers: { GET: handler, POST: handler } },
});
