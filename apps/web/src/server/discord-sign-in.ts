import { ApiError, type CallerProfile, toCallerProfile } from '~/server/api';
import { DISCORD_SCOPES, placeholderEmail } from '~/server/auth';
import type { App } from '~/server/app';
import type { Env } from '~/server/env';

export const MAX_CODE_LENGTH = 512;

/** What the app opens Discord's in-app authorize screen with. */
export type OAuthConfig = { clientId: string; redirectUri: string; scopes: string[] };

export type DiscordUser = {
	id: string;
	username: string;
	global_name?: string | null;
	discriminator?: string;
	avatar?: string | null;
};

function discordUrl(env: Env, path: string): URL {
	return new URL(path, `${env.DISCORD_API_URL.replace(/\/$/, '')}/`);
}

/**
 * @description Describes the OAuth request the app makes. The redirect URI is the one Better Auth's web
 * sign-in uses, so Discord needs only one registered.
 * @param env The validated environment.
 * @returns The client id, redirect URI and scopes.
 */
export function oauthConfig(env: Env): OAuthConfig {
	return {
		clientId: env.DISCORD_CLIENT_ID,
		redirectUri: new URL('/api/auth/callback/discord', env.PUBLIC_URL).href,
		scopes: DISCORD_SCOPES,
	};
}

/**
 * @description Builds a Discord user's avatar URL, animated when the hash says so; users without one get
 * the default avatar Discord shows them.
 * @param user The Discord user.
 * @returns The avatar URL.
 */
export function avatarUrl(user: DiscordUser): string {
	if (user.avatar) {
		const format = user.avatar.startsWith('a_') ? 'gif' : 'png';

		return `https://cdn.discordapp.com/avatars/${user.id}/${user.avatar}.${format}`;
	}

	// Accounts that still have a legacy discriminator pick their default avatar from it.
	const index =
		user.discriminator && user.discriminator !== '0'
			? Number.parseInt(user.discriminator, 10) % 5
			: Number((BigInt(user.id) >> 22n) % 6n);

	return `https://cdn.discordapp.com/embed/avatars/${index}.png`;
}

/** The Discord user a token exchange signed in, and the scopes it granted. */
type DiscordGrant = { user: DiscordUser; scope?: string };

/** What signing in returns to the app. */
export type DiscordSignIn = { token: string; user: CallerProfile };

function isDiscordUser(value: unknown): value is DiscordUser {
	if (typeof value !== 'object' || value === null || !('id' in value) || !('username' in value)) {
		return false;
	}

	const { id, username } = value;

	return typeof id === 'string' && /^\d+$/.test(id) && typeof username === 'string';
}

async function fetchDiscordUser(env: Env, code: string): Promise<DiscordGrant> {
	const response = await fetch(discordUrl(env, 'oauth2/token'), {
		method: 'POST',
		headers: { 'content-type': 'application/x-www-form-urlencoded' },
		body: new URLSearchParams({
			client_id: env.DISCORD_CLIENT_ID,
			client_secret: env.DISCORD_CLIENT_SECRET,
			grant_type: 'authorization_code',
			code,
			redirect_uri: oauthConfig(env).redirectUri,
		}),
	});

	if (response.status === 400 || response.status === 401) {
		throw new ApiError(
			'invalid_request',
			'The Discord authorization code is invalid or expired.',
		);
	}

	if (!response.ok) {
		throw new Error(`Discord answered ${response.status} to the token exchange.`);
	}

	const token = (await response.json()) as { access_token?: unknown; scope?: unknown };

	if (typeof token.access_token !== 'string') {
		throw new Error("Discord's token exchange returned no access token.");
	}

	const profile = await fetch(discordUrl(env, 'users/@me'), {
		headers: { authorization: `Bearer ${token.access_token}` },
	});

	if (!profile.ok) {
		throw new Error(`Discord answered ${profile.status} for the signed-in user.`);
	}

	const user: unknown = await profile.json();

	if (!isDiscordUser(user)) {
		throw new Error('Discord returned a malformed user.');
	}

	return { user, scope: typeof token.scope === 'string' ? token.scope : undefined };
}

async function findOrCreateUser(
	app: App,
	user: DiscordUser,
	scope: string | undefined,
): Promise<string> {
	const { internalAdapter } = await app.auth.$context;
	const profile = { name: user.global_name || user.username, image: avatarUrl(user) };
	const linked = await internalAdapter.findAccountByKey({
		providerId: 'discord',
		accountId: user.id,
	});

	if (linked) {
		// Keeps the name and avatar current, as the profile Discord just returned shows them.
		await internalAdapter.updateUser(linked.userId, profile);

		return linked.userId;
	}

	const created = await internalAdapter.createOAuthUser(
		{ ...profile, email: placeholderEmail(user.id), emailVerified: false },
		{ providerId: 'discord', accountId: user.id, scope },
	);

	return created.user.id;
}

/**
 * @description Signs a user in with a code from Discord's in-app OAuth screen: exchanges it, finds or
 * creates the account linked to that Discord account, and opens a session.
 * @param app The app.
 * @param code The authorization code Discord returned to the app.
 * @returns The session token the app sends as a bearer token, and the signed-in user.
 */
export async function signInWithDiscordCode(app: App, code: string): Promise<DiscordSignIn> {
	const { user, scope } = await fetchDiscordUser(app.env, code);
	const userId = await findOrCreateUser(app, user, scope);
	const { internalAdapter } = await app.auth.$context;
	const [session, stored] = await Promise.all([
		internalAdapter.createSession(userId),
		internalAdapter.findUserById(userId),
	]);

	if (!stored) {
		throw new Error(`User ${userId} vanished while signing in.`);
	}

	return { token: session.token, user: toCallerProfile(stored) };
}
