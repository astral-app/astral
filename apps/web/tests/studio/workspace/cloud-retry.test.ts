import { beforeEach, expect, jest, test } from 'bun:test';

import type { CloudState } from '~/studio/workspace/projects';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

const FIRST_RETRY_MS = 5000;

let online: boolean;
let refusal: number | undefined;
let syncs: number;

async function answer(address: string, { body }: RequestInit = {}) {
	if (!online) {
		throw new TypeError('Failed to fetch');
	}

	if (refusal) {
		return Response.json({ message: 'Refused.' }, { status: refusal });
	}

	if (new URL(address).pathname.endsWith('/workspace')) {
		syncs += 1;

		return Response.json(JSON.parse(String(body)) as CloudState);
	}

	return Response.json({ user: { id: '1', name: 'Ada', image: null } });
}

beforeEach(() => {
	online = true;
	refusal = undefined;
	syncs = 0;
	browserStorage();
	localStorage.setItem('astral.playground.session', 'signed-in');
	Object.assign(globalThis, { fetch: answer });
});

async function settle() {
	for (let turn = 0; turn < 200; turn += 1) {
		await Promise.resolve();
	}
}

test('signs in and syncs by itself once the connection is back', async () => {
	jest.useFakeTimers();
	online = false;

	const { cloud } = openStudio().workspace;

	await cloud.start();
	expect(cloud.signedIn).toBe(false);
	expect(cloud.status).toMatchObject({ kind: 'failed', retryAt: expect.any(Number) });

	jest.advanceTimersByTime(FIRST_RETRY_MS);
	await settle();
	expect(cloud.status.kind).toBe('failed');

	online = true;
	jest.advanceTimersByTime(FIRST_RETRY_MS);
	await settle();
	expect(syncs).toBe(0);

	jest.advanceTimersByTime(FIRST_RETRY_MS);
	jest.useRealTimers();
	await Bun.sleep(20);
	expect(cloud.signedIn).toBe(true);
	expect(cloud.status.kind).toBe('synced');
	expect(syncs).toBe(1);
});

test('does not repeat what the service will refuse again', async () => {
	refusal = 413;

	const { cloud } = openStudio().workspace;

	await cloud.start();
	expect(cloud.status).toEqual({ kind: 'failed', message: 'Refused.' });
});
