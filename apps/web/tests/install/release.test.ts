import { afterEach, expect, test } from 'bun:test';

import { fetchLatestRelease } from '~/install/release';

const realFetch = globalThis.fetch;

afterEach(() => {
	globalThis.fetch = realFetch;
});

test('the slim IPA never stands in for the full one', async () => {
	const names = ['astral-0.48.0-slim.ipa', 'astral-0.48.0.ipa'];
	const assets = names.map((name) => ({ name, size: 1, browser_download_url: name }));
	const release = { tag_name: 'v0.48.0', published_at: '', assets };
	globalThis.fetch = (async () => Response.json([release])) as unknown as typeof fetch;

	const files = (await fetchLatestRelease())?.files;

	expect(files?.ipa?.url).toBe('astral-0.48.0.ipa');
	expect(files?.['ipa-slim']?.url).toBe('astral-0.48.0-slim.ipa');
});

test('the slim Android bundle never stands in for the full one', async () => {
	const names = ['astral-slim.apks', 'astral.apks'];
	const assets = names.map((name) => ({ name, size: 1, browser_download_url: name }));
	const release = { tag_name: 'v0.50.0', published_at: '', assets };
	globalThis.fetch = (async () => Response.json([release])) as unknown as typeof fetch;

	const files = (await fetchLatestRelease())?.files;

	expect(files?.apks?.url).toBe('astral.apks');
	expect(files?.['apks-slim']?.url).toBe('astral-slim.apks');
});
