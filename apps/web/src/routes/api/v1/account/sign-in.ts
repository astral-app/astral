import { createFileRoute } from '@tanstack/solid-router';

import { MAX_CODE_LENGTH, signInWithDiscordCode } from '~/server/discord-sign-in';
import { ApiError, endpoint, readJson } from '~/server/api';

const MAX_BODY_BYTES = 4096;

export const Route = createFileRoute('/api/v1/account/sign-in')({
	server: {
		handlers: {
			POST: endpoint(async (app, request) => {
				const invalid = new ApiError(
					'invalid_request',
					'Send the Discord authorization code.',
				);
				const { code } = ((await readJson(request, MAX_BODY_BYTES, invalid)) ?? {}) as {
					code?: unknown;
				};

				if (typeof code !== 'string' || !code || code.length > MAX_CODE_LENGTH) {
					throw invalid;
				}

				return signInWithDiscordCode(app, code);
			}),
		},
	},
});
