import { describe, expect, test } from 'bun:test';

import { openPullRequest } from '~/playground/publish/pull-request';
import type { JsonValue } from '~/server/sync';

type Body = Record<string, JsonValue>;

type Call = { method: string; path: string; body?: Body };

function fakeGithub(canPush: boolean) {
	const calls: Call[] = [];
	const replies: Record<string, Body> = {
		'GET /user': { login: 'adrian' },
		'GET /repos/astral-app/astral': {
			full_name: 'astral-app/astral',
			default_branch: 'main',
			permissions: { push: canPush },
		},
		'POST /repos/astral-app/astral/forks': { full_name: 'adrian/astral' },
		'GET /repos/adrian/astral/git/ref/heads/main': { object: { sha: 'tip' } },
		'POST /repos/adrian/astral/merge-upstream': {},
		'GET /repos/astral-app/astral/git/ref/heads/main': { object: { sha: 'tip' } },
		'GET /repos/astral-app/astral/git/commits/tip': { tree: { sha: 'base-tree' } },
		'POST /repos/adrian/astral/git/trees': { sha: 'tree' },
		'POST /repos/astral-app/astral/git/trees': { sha: 'tree' },
		'POST /repos/adrian/astral/git/commits': { sha: 'commit' },
		'POST /repos/astral-app/astral/git/commits': { sha: 'commit' },
		'POST /repos/adrian/astral/git/refs': {},
		'POST /repos/astral-app/astral/git/refs': {},
		'POST /repos/astral-app/astral/pulls': {
			html_url: 'https://github.com/astral-app/astral/pull/1',
		},
	};
	const request = (async (url: string, init: RequestInit) => {
		const path = url.replace('https://api.github.com', '');
		const method = init.method ?? 'GET';
		const body = typeof init.body === 'string' ? (JSON.parse(init.body) as Body) : undefined;
		const reply = replies[`${method} ${path}`];

		calls.push({ method, path, body });

		return new Response(JSON.stringify(reply ?? {}), { status: reply ? 200 : 404 });
	}) as typeof fetch;

	return { calls, request };
}

const OPTIONS = {
	token: 'token',
	repository: 'astral-app/astral',
	branch: 'add-greeter',
	files: [{ path: 'packages/addons/plugins/greeter/main.lua', text: 'print("hi")' }],
	title: 'feat(plugins): add Greeter',
	body: 'Adds Greeter.',
};

describe('openPullRequest', () => {
	test('forks, commits the files onto the upstream tip and opens the pull request from the fork', async () => {
		const github = fakeGithub(false);
		const url = await openPullRequest(OPTIONS, github.request);
		const pull = github.calls.find((call) => call.path.endsWith('/pulls'));
		const tree = github.calls.find((call) => call.path.endsWith('/git/trees'));

		expect(url).toBe('https://github.com/astral-app/astral/pull/1');
		expect(tree?.path).toBe('/repos/adrian/astral/git/trees');
		expect(tree?.body?.base_tree).toBe('base-tree');
		expect(pull?.body?.head).toBe('adrian:add-greeter');
		expect(pull?.body?.base).toBe('main');
	});

	test('pushes a branch to the repository itself when the user can', async () => {
		const github = fakeGithub(true);

		await openPullRequest(OPTIONS, github.request);

		expect(github.calls.some((call) => call.path.endsWith('/forks'))).toBe(false);
		expect(github.calls.find((call) => call.path.endsWith('/pulls'))?.body?.head).toBe(
			'add-greeter',
		);
	});
});
