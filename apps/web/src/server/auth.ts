import { drizzleAdapter } from "@better-auth/drizzle-adapter/relations-v2";
import { betterAuth } from "better-auth";
import { bearer } from "better-auth/plugins";
import type { Database } from "~/server/db/database";
import { tables } from "~/server/db/schema";
import type { Env } from "~/server/env";

/** The Discord scopes web and in-app sign-in request; no email, so sign-up never needs one. */
export const DISCORD_SCOPES = ["identify"];

const SESSION_DAYS = 180;

// `.invalid` is reserved (RFC 2606), so nothing can ever be delivered to these addresses.
export function placeholderEmail(discordId: string): string {
	return `${discordId}@discord.invalid`;
}

/**
 * @description Builds the Better Auth instance: Discord is the only way in, and the app sends its session
 * token as a bearer token. Sessions last 180 days and roll on use, as the app expects.
 * @param env The validated environment.
 * @param db The open database.
 * @returns The configured Better Auth instance.
 */
export function createAuth(env: Env, db: Database) {
	return betterAuth({
		appName: "astral",
		baseURL: env.PUBLIC_URL,
		secret: env.BETTER_AUTH_SECRET,
		trustedOrigins: [env.PUBLIC_URL],
		database: drizzleAdapter(db, { provider: "pg", schema: tables }),
		session: {
			freshAge: 0,
			expiresIn: 60 * 60 * 24 * SESSION_DAYS,
			updateAge: 60 * 60 * 24,
		},
		socialProviders: {
			discord: {
				clientId: env.DISCORD_CLIENT_ID,
				clientSecret: env.DISCORD_CLIENT_SECRET,
				disableDefaultScope: true,
				scope: DISCORD_SCOPES,
				mapProfileToUser: (profile) => ({ email: placeholderEmail(profile.id), emailVerified: false }),
			},
		},
		plugins: [bearer()],
	});
}

export type Auth = ReturnType<typeof createAuth>;
export type User = Auth["$Infer"]["Session"]["user"];
