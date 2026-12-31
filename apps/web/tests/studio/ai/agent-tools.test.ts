import { describe, expect, mock, test } from 'bun:test';

import type { AgentSession, AgentTool } from '~/studio/ai/agent-tools';

mock.module('~/studio/engine/engine', () => ({ engine: { test: () => '' } }));
mock.module('~/studio/engine/tools', () => ({ stringifyToml: () => '' }));
mock.module('~/studio/sim/phone-canvas', () => ({ phoneSnapshot: () => null }));
mock.module('~/studio/testing/run-tests', () => ({
	runTests: () => Promise.resolve([]),
	testFiles: (files: object) => Object.keys(files).filter((path) => path.startsWith('tests/')),
}));

const { agentTools, offerToAgent } = await import('~/studio/ai/agent-tools');
const { inFront, screenLines } = await import('~/studio/ai/screen-lines');

const SCREEN = {
	kind: 'view',
	children: [
		{
			kind: 'view',
			props: { accessibilityId: 'save', role: 'button' },
			children: [{ kind: 'text', props: { text: 'Save' } }],
		},
		{
			kind: 'view',
			props: { role: 'switch', accessibilityLabel: 'Loud', accessibilityChecked: true },
		},
		{ kind: 'text', props: { accessibilityHidden: true, text: 'behind' } },
	],
};

function studio(changes: Partial<AgentSession> = {}) {
	const ran: string[] = [];
	const sent: string[] = [];
	const session = {
		source: 'print(1)',
		files: {},
		paths: [],
		problems: [],
		entries: new Map(),
		hotReloading: false,
		coEditing: undefined,
		async runSource(source: string) {
			session.source = source;
			ran.push(source);
		},
		control: {
			addonId: 'draft',
			problem: null,
			notes: [{ text: 'hello' }],
			phone: {
				frame: { tree: SCREEN },
				async dev(_: string, route: string, body: unknown) {
					sent.push(`${route} ${JSON.stringify(body)}`);

					return { status: 200, body: route === '/press' ? { pressed: true } : SCREEN };
				},
			},
		},
		...changes,
	} as unknown as AgentSession;

	return { session, ran, sent };
}

function tool(session: AgentSession, name: string): AgentTool {
	return agentTools(session).find((found) => found.name === name) as AgentTool;
}

describe('tools for the browser agent', () => {
	test('nothing publishes or reaches a real phone', () => {
		expect(agentTools(studio().session).map(({ name }) => name)).toEqual([
			'search_api',
			'read_plugin',
			'write_plugin',
			'read_screen',
			'tap',
			'open_page',
			'run_tests',
		]);
	});

	test('a written file is run and reported', async () => {
		const { session, ran } = studio();
		const write = tool(session, 'write_plugin');

		expect(await write.execute({ source: 'print(2)' })).toContain('hello');
		await write.execute({ path: 'lib/a.lua', source: 'return 1' });
		expect(ran).toEqual(['print(2)', 'print(2)']);
		expect(session.files).toEqual({ 'lib/a.lua': 'return 1' });
		expect(await write.execute({ path: '../a.lua', source: '' })).toContain('Use letters');
	});

	test('an edit that would reach a phone or a person is refused', async () => {
		for (const shared of [{ hotReloading: true }, { coEditing: Object.create(null) }]) {
			const { session, ran } = studio(shared);

			expect(await tool(session, 'write_plugin').execute({ source: '' })).toContain(
				'The author must stop it',
			);
			expect(ran).toEqual([]);
			expect(session.source).toBe('print(1)');
		}
	});

	test('a tap finds a control by its text and answers with the screen', async () => {
		const { session, sent } = studio();
		const shown = await tool(session, 'tap').execute({ target: 'text:Save' });

		expect(sent).toContain('/press {"identifier":"save","after":0}');
		expect(shown).toBe('button id save\n"Save"\nswitch "Loud" (on)');
		expect(await tool(session, 'tap').execute({ target: 'text:Gone' })).toContain(
			'is not on the screen',
		);
	});

	test('what a sheet or an open page covers is left out', () => {
		const said = (text: string) => ({ kind: 'text', props: { text } });
		const page = (text: string, props = {}) => ({
			kind: 'view',
			props,
			children: [said(text)],
		});
		const pages = {
			kind: 'navigator',
			props: { index: 1 },
			children: ['a', 'b', 'c'].map((text) => page(text)),
		};

		expect(screenLines(inFront(pages))).toEqual(['"b"']);
		expect(
			screenLines(
				inFront({
					kind: 'view',
					children: [pages, page('top', { presentation: 'modal' }), said('toast')],
				}),
			),
		).toEqual(['"top"', '"toast"']);
	});

	test('the tests run on the files as they are now', async () => {
		const { session } = studio({ files: { 'tests/a.lua': 'x' } });
		const run = agentTools(session, async (files) => {
			expect(Object.keys(files)).toEqual(['tests/a.lua', 'main.lua']);

			return [
				{
					file: 'tests/a.lua',
					platform: 'ios',
					ok: false,
					output: ['one'],
					error: 'two',
					milliseconds: 1,
				},
			];
		}).find(({ name }) => name === 'run_tests') as AgentTool;

		expect(await run.execute({})).toBe('failed: tests/a.lua on ios\none\ntwo');
		expect(await tool(studio().session, 'run_tests').execute({})).toContain('has no tests');
	});

	test('the tools are offered once and taken away', () => {
		const signals: AbortSignal[] = [];
		const withdraw = offerToAgent(studio().session, {
			registerTool: (_, { signal }) => void signals.push(signal),
		});

		expect(signals).toHaveLength(7);
		withdraw();
		expect(signals.every(({ aborted }) => aborted)).toBe(true);
	});
});
