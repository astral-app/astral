import { type App, getApp } from '~/server/app';
import type { JsonValue } from '~/server/sync';
import type { User } from '~/server/auth';

const STATUS = {
	invalid_request: 400,
	unauthorized: 401,
	not_found: 404,
	sync_conflict: 409,
	sync_document_too_large: 413,
	internal_error: 500,
} as const;

export type ApiErrorCode = keyof typeof STATUS;

/** A failure reported to the caller as `{ code, message }`, the shape the astral app reads. */
export class ApiError extends Error {
	constructor(
		public readonly code: ApiErrorCode,
		message: string,
	) {
		super(message);
		this.name = 'ApiError';
	}

	toResponse(): Response {
		return Response.json(
			{ code: this.code, message: this.message },
			{ status: STATUS[this.code] },
		);
	}
}

/** The account a caller sees, as `/v1/account/me` and sign-in return it. */
export type CallerProfile = { id: string; name: string; image: string | null; role: 'user' };

/**
 * Narrows a stored user to what the caller may see.
 * @returns The caller's profile.
 */
export function toCallerProfile({
	id,
	name,
	image,
}: Pick<User, 'id' | 'name' | 'image'>): CallerProfile {
	return { id, name, image: image ?? null, role: 'user' };
}

/**
 * @description Reads the signed-in user from the bearer token or the session cookie.
 * @param app The app.
 * @param request The request.
 * @returns The user. Throws `unauthorized` when there is none.
 */
export async function requireUser(app: App, request: Request): Promise<User> {
	const session = await app.auth.api.getSession({ headers: request.headers });

	if (!session) {
		throw new ApiError('unauthorized', 'Sign in with Discord first.');
	}

	return session.user;
}

/**
 * @description Reads a JSON body no larger than a limit.
 * @param request The request.
 * @param maxBytes The largest body accepted.
 * @param tooLarge The error a larger body fails with.
 * @returns The parsed body. Throws `invalid_request` when it is not JSON.
 */
export async function readJson(
	request: Request,
	maxBytes: number,
	tooLarge: ApiError,
): Promise<JsonValue> {
	const body = await request.arrayBuffer();

	if (body.byteLength > maxBytes) {
		throw tooLarge;
	}

	try {
		return JSON.parse(new TextDecoder().decode(body));
	} catch {
		throw new ApiError('invalid_request', 'The request body is not JSON.');
	}
}

type HandlerArgs = { request: Request };
type Handler = (args: HandlerArgs) => Promise<Response>;

/**
 * @description Wraps an endpoint as a server route handler: its result is sent as JSON, an `ApiError`
 * as its response, and anything else as a logged `internal_error`.
 * @param run The endpoint.
 * @returns The handler to place under a method in `server.handlers`.
 */
export function endpoint<Result>(run: (app: App, request: Request) => Promise<Result>): Handler {
	return async ({ request }) => {
		try {
			return Response.json(await run(getApp(), request));
		} catch (error) {
			if (error instanceof ApiError) {
				return error.toResponse();
			}

			console.error(
				`Failed to answer ${request.method} ${new URL(request.url).pathname}:`,
				error,
			);

			return new ApiError('internal_error', 'Something went wrong. Try again.').toResponse();
		}
	};
}
