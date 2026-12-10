/** The settings the server reads from the environment; see `.env.example`. */
export type Env = {
	/** The interface the server binds; loopback by default so only the reverse proxy reaches it. */
	HOST: string;
	PORT: number;
	/** Where this app is reachable, e.g. `https://astral.llc`; Discord redirects back under it. */
	PUBLIC_URL: string;
	/** The pooled connection (pgbouncer, transaction mode) every query runs over. */
	DATABASE_URL: string;
	/** The direct connection migrations run over, past pgbouncer. */
	DATABASE_DIRECT_URL: string;
	BETTER_AUTH_SECRET: string;
	DISCORD_CLIENT_ID: string;
	DISCORD_CLIENT_SECRET: string;
	DISCORD_API_URL: string;
};

function read(name: string, fallback?: string): string {
	const value = process.env[name] || fallback;

	if (!value) {
		throw new Error(`Set ${name} in the environment.`);
	}

	return value;
}

function url(name: string, fallback?: string): string {
	const value = read(name, fallback);

	if (!URL.canParse(value)) {
		throw new Error(`${name} must be a URL.`);
	}

	return value;
}

/**
 * @description Reads and checks the server's environment.
 * @returns The settings. Throws naming the first one that is missing or malformed.
 */
export function parseEnv(): Env {
	const port = Number(read('PORT', '3200'));

	if (!Number.isInteger(port) || port < 1 || port > 65_535) {
		throw new Error('PORT must be a port from 1 to 65535.');
	}

	const secret = read('BETTER_AUTH_SECRET');

	if (secret.length < 32) {
		throw new Error('BETTER_AUTH_SECRET must be at least 32 characters.');
	}

	return {
		HOST: read('HOST', '127.0.0.1'),
		PORT: port,
		PUBLIC_URL: url('PUBLIC_URL'),
		DATABASE_URL: url('DATABASE_URL'),
		DATABASE_DIRECT_URL: url('DATABASE_DIRECT_URL'),
		BETTER_AUTH_SECRET: secret,
		DISCORD_CLIENT_ID: read('DISCORD_CLIENT_ID'),
		DISCORD_CLIENT_SECRET: read('DISCORD_CLIENT_SECRET'),
		DISCORD_API_URL: url('DISCORD_API_URL', 'https://discord.com/api/v10'),
	};
}
