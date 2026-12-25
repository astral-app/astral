import type { JsonObject } from '~/json';

const SERVER_URL = 'https://api.astral.llc/v1/studio/server';
const KEPT_IN = 'astral-mirrored-server';
const PATIENCE_MS = 3000;
const LONGEST_WAIT_MS = 8000;

function sleep(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

async function keep(response: Response) {
	try {
		await (await caches.open(KEPT_IN)).put(SERVER_URL, response);
	} catch {
		return;
	}
}

async function readKept(): Promise<JsonObject | null> {
	try {
		const kept = await (await caches.open(KEPT_IN)).match(SERVER_URL);

		return kept ? ((await kept.json()) as JsonObject) : null;
	} catch {
		return null;
	}
}

async function fetchLatest(): Promise<JsonObject | null> {
	try {
		const response = await fetch(SERVER_URL, { signal: AbortSignal.timeout(LONGEST_WAIT_MS) });

		if (!response.ok) {
			return null;
		}

		const copy = response.clone();
		const server = (await response.json()) as JsonObject;

		await keep(copy);

		return server;
	} catch {
		return null;
	}
}

/**
 * The astral server as the simulated phone shows it. A slow or failed answer falls back to the last copy this browser
 * got, and only a browser that never got one goes without.
 * @param patience How long to wait before the kept copy is used, in milliseconds.
 * @returns The server, or null for the phone's own sample server.
 */
export async function mirroredServer(patience = PATIENCE_MS): Promise<JsonObject | null> {
	const latest = fetchLatest();
	const kept = await readKept();

	return kept
		? ((await Promise.race([latest, sleep(patience).then(() => null)])) ?? kept)
		: latest;
}
