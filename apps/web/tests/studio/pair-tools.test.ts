import { describe, expect, test } from 'bun:test';

import { fencedLua, runReport, searchApi } from '~/studio/ai/pair-tools';

const ENTRIES = [
	{
		path: 'astral.toasts.success',
		kind: 'function' as const,
		detail: '(title, options?)',
		doc: 'Shows a green toast.',
	},
	{
		path: 'astral.ui.region',
		kind: 'function' as const,
		detail: '(anchor, tree, options?)',
		doc: 'Puts a whole region under a node.',
	},
	{
		path: 'astral.time.after',
		kind: 'function' as const,
		detail: '(ms, fn)',
		doc: 'Runs fn later, like a toast timer.',
	},
];

describe('pair tools', () => {
	test('path matches rank above doc matches', () => {
		const found = searchApi(ENTRIES, 'toast').split('\n');

		expect(found[0]).toStartWith('astral.toasts.success');
		expect(found[2]).toStartWith('astral.time.after');
		expect(searchApi(ENTRIES, 'nothing-here')).toContain('Nothing in the API matches');
	});

	test('a run report names the failure, the problems and the log', () => {
		expect(runReport([], null, [])).toBe('The plugin is running.\nNo lint problems.');

		const report = runReport(
			[
				{ line: 3, severity: 'error', message: 'unknown astral.ui.tost' },
				{ line: 4, severity: 'info', message: 'tip' },
			],
			'main.lua:3: attempt to call a nil value',
			['hello'],
		);
		expect(report).toContain('The plugin failed: main.lua:3');
		expect(report).toContain('line 3: error: unknown astral.ui.tost');
		expect(report).not.toContain('tip');
		expect(report).toEndWith('Log:\nhello');
	});

	test('fenced Lua is pulled out of a reply', () => {
		expect(fencedLua('Here:\n```lua\nprint(1)\n```\nDone')).toBe('print(1)\n');
		expect(fencedLua('no code')).toBeUndefined();
	});
});
