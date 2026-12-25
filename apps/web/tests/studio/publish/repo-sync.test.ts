import { describe, expect, test } from 'bun:test';

import type { ManifestChange, SyncStep } from '~/studio/engine/tools';
import { syncWithGithub } from '~/studio/publish/repo-sync';
import type { JsonValue } from '~/json';

type Body = Record<string, JsonValue>;

type Call = { method: string; path: string; body?: Body };

const MAIN = '/repos/adrian/plugins/contents/greeter/main.lua';
const MANIFEST = '/repos/adrian/plugins/contents/greeter/manifest.toml';

function isPut(call: Call): boolean {
	return call.method === 'PUT';
}

function encoded(text: string): string {
	return Buffer.from(text, 'utf8').toString('base64');
}

type Remote = { main?: string; manifest?: string };

function fakeGithub({ main, manifest }: Remote) {
	const calls: Call[] = [];
	const request = (async (url: string, init: RequestInit) => {
		const path = url.replace('https://api.github.com', '').split('?')[0] ?? '';
		const method = init.method ?? 'GET';
		const body = typeof init.body === 'string' ? (JSON.parse(init.body) as Body) : undefined;

		calls.push({ method, path, body });

		if (method === 'PUT') {
			return new Response(JSON.stringify({ content: { sha: 'pushed' } }));
		}

		const text = path === MANIFEST ? manifest : main;

		if (text !== undefined) {
			return new Response(JSON.stringify({ sha: 'remote', content: encoded(text) }));
		}

		return new Response('{}', { status: 404 });
	}) as typeof fetch;

	return { calls, request };
}

const TOOLS = {
	updatedManifest: ({ manifest, name }: ManifestChange) =>
		name ? manifest.replace(/name = .*/, `name = "${name}"`) : manifest,
	updatedTheme: (theirs: string, ours: string) => `${theirs}${ours}`,
};

function options(remote: Remote, step: SyncStep) {
	const github = fakeGithub(remote);

	return {
		github,
		sync: {
			token: 'token',
			link: {
				repository: 'adrian/plugins',
				branch: 'main',
				folder: '/greeter/',
				base: 'base',
			},
			source: 'print("mine")',
			main: 'main.lua',
			manifest: {
				text: 'id = "studio.greeter"\n',
				name: null as string | null,
				min_api_version: '0.1.0',
				permissions: [],
			},
			request: github.request,
			tools: { ...TOOLS, syncPlan: () => step },
		},
	};
}

describe('syncWithGithub', () => {
	test('pulls the remote main.lua when only the repository moved', async () => {
		const { github, sync } = options({ main: 'print("theirs ✓")' }, 'pull');
		const result = await syncWithGithub(sync);

		expect(result).toEqual({ step: 'pull', source: 'print("theirs ✓")', base: 'remote' });
		expect(github.calls.map((call) => call.method)).toEqual(['GET']);
	});

	test('pushes main.lua and a changed manifest onto the remote file', async () => {
		const { github, sync } = options({ main: 'print("old")' }, 'push');
		const result = await syncWithGithub(sync);
		const puts = github.calls.filter(isPut);

		expect(result).toEqual({ step: 'push', source: 'print("mine")', base: 'pushed' });
		expect(puts.map((call) => call.path)).toEqual([MANIFEST, MAIN]);
		expect(puts[1]?.body).toMatchObject({
			branch: 'main',
			sha: 'remote',
			content: encoded('print("mine")'),
		});
		expect(puts[0]?.body?.sha).toBeUndefined();
	});

	test('never replaces a manifest that is already there', async () => {
		const theirs = 'id = "astral.greeter"\nname = "Greeter"\nversion = "1.4.2"\n';
		const same = options({ main: 'print("old")', manifest: theirs }, 'push');
		const renamed = options({ main: 'print("old")', manifest: theirs }, 'push');

		await syncWithGithub(same.sync);
		expect(same.github.calls.filter(isPut).map((call) => call.path)).toEqual([MAIN]);

		renamed.sync.manifest.name = 'Hello';
		await syncWithGithub(renamed.sync);
		expect(renamed.github.calls.filter(isPut)[0]?.body).toMatchObject({
			sha: 'remote',
			content: encoded(theirs.replace('Greeter', 'Hello')),
		});
	});

	test('pushes a theme into the file that is there', async () => {
		const { github, sync } = options({ main: 'theirs;' }, 'push');

		await syncWithGithub({ ...sync, source: 'ours', manifest: undefined });
		expect(github.calls.filter(isPut).map((call) => call.body?.content)).toEqual([
			encoded('theirs;ours'),
		]);
	});

	test('leaves both sides alone on a conflict until the user picks one', async () => {
		const conflicted = options({ main: 'print("theirs")' }, 'conflict');
		const kept = options({ main: 'print("theirs")' }, 'conflict');

		expect(await syncWithGithub(conflicted.sync)).toEqual({
			step: 'conflict',
			source: 'print("mine")',
			base: 'base',
		});
		expect(conflicted.github.calls.some((call) => call.method === 'PUT')).toBe(false);
		expect((await syncWithGithub({ ...kept.sync, choice: 'keep-mine' })).step).toBe('push');
	});
});
