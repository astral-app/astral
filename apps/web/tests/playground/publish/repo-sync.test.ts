import { describe, expect, test } from 'bun:test';

import type { SyncStep } from '~/playground/engine/tools';
import { syncWithGithub } from '~/playground/publish/repo-sync';
import type { JsonValue } from '~/server/sync';

type Body = Record<string, JsonValue>;

type Call = { method: string; path: string; body?: Body };

const MAIN = '/repos/adrian/plugins/contents/greeter/main.lua';
const MANIFEST = '/repos/adrian/plugins/contents/greeter/manifest.toml';

function encoded(text: string): string {
	return Buffer.from(text, 'utf8').toString('base64');
}

function fakeGithub(remote: string | undefined) {
	const calls: Call[] = [];
	const request = (async (url: string, init: RequestInit) => {
		const path = url.replace('https://api.github.com', '').split('?')[0] ?? '';
		const method = init.method ?? 'GET';
		const body = typeof init.body === 'string' ? (JSON.parse(init.body) as Body) : undefined;

		calls.push({ method, path, body });

		if (method === 'PUT') {
			return new Response(JSON.stringify({ content: { sha: 'pushed' } }));
		}

		if (path === MAIN && remote !== undefined) {
			return new Response(JSON.stringify({ sha: 'remote', content: encoded(remote) }));
		}

		return new Response('{}', { status: 404 });
	}) as typeof fetch;

	return { calls, request };
}

function options(remote: string | undefined, step: SyncStep) {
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
			manifest: 'id = "astral.greeter"\n',
			request: github.request,
			plan: () => step,
		},
	};
}

describe('syncWithGithub', () => {
	test('pulls the remote main.lua when only the repository moved', async () => {
		const { github, sync } = options('print("theirs ✓")', 'pull');
		const result = await syncWithGithub(sync);

		expect(result).toEqual({ step: 'pull', source: 'print("theirs ✓")', base: 'remote' });
		expect(github.calls.map((call) => call.method)).toEqual(['GET']);
	});

	test('pushes main.lua and a changed manifest onto the remote file', async () => {
		const { github, sync } = options('print("old")', 'push');
		const result = await syncWithGithub(sync);
		const puts = github.calls.filter((call) => call.method === 'PUT');

		expect(result).toEqual({ step: 'push', source: 'print("mine")', base: 'pushed' });
		expect(puts.map((call) => call.path)).toEqual([MAIN, MANIFEST]);
		expect(puts[0]?.body).toMatchObject({
			branch: 'main',
			sha: 'remote',
			content: encoded('print("mine")'),
		});
		expect(puts[1]?.body?.sha).toBeUndefined();
	});

	test('leaves both sides alone on a conflict until the user picks one', async () => {
		const conflicted = options('print("theirs")', 'conflict');
		const kept = options('print("theirs")', 'conflict');

		expect(await syncWithGithub(conflicted.sync)).toEqual({
			step: 'conflict',
			source: 'print("mine")',
			base: 'base',
		});
		expect(conflicted.github.calls.some((call) => call.method === 'PUT')).toBe(false);
		expect((await syncWithGithub({ ...kept.sync, choice: 'keep-mine' })).step).toBe('push');
	});
});
