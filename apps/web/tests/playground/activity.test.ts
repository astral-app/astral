import { describe, expect, test } from 'bun:test';

import { costText, openedUi, timeline, type ActivityEntry, type Run } from '~/playground/activity';

const ID = 'studio.probe';

function run(id: number, parent: number, fields: Partial<Run> = {}): Run {
	return {
		kind: 'run',
		id,
		run: parent,
		plugin: ID,
		at: id,
		stage: 'start',
		times: 1,
		ms: 1,
		instructions: 0,
		...fields,
	};
}

describe('activity', () => {
	test('groups what happened under the outermost run', () => {
		const entries: ActivityEntry[] = [
			run(1, 0),
			{ kind: 'log', id: 2, run: 1, plugin: ID, at: 2, text: 'hello' },
			run(3, 1, { stage: 'composer_button', error: 'boom' }),
			{ kind: 'call', id: 4, run: 3, plugin: ID, at: 4, path: 'ui.toast', arguments: ['Hi'] },
			run(5, 0, { stage: 'timer', times: 3 }),
		];
		const steps = timeline(entries);

		expect(steps.map((step) => step.run.id)).toEqual([1, 5]);
		expect(steps[0].entries.map((entry) => entry.text)).toEqual([
			'hello',
			'composer button',
			'boom',
			'ui.toast("Hi")',
		]);
	});

	test('leaves out what has no run', () => {
		expect(
			timeline([{ kind: 'log', id: 1, run: 0, plugin: ID, at: 0, text: 'loose' }]),
		).toEqual([]);
	});

	test('finds opened sheets and toasts once', () => {
		function call(id: number, path: string, ...args: string[]): ActivityEntry {
			return { kind: 'call', id, run: 1, plugin: ID, at: 0, path, arguments: args };
		}

		expect(
			openedUi([
				call(1, 'toasts.success', 'Saved'),
				call(2, 'toasts.success', 'Saved'),
				call(3, 'ui.toast', 'Title', 'Body'),
				call(4, 'storage.set', 'key', 'value'),
			]),
		).toEqual([
			{ kind: 'toast', spec: { title: 'Saved', tone: 'success' } },
			{ kind: 'toast', spec: { title: 'Title', content: 'Body' } },
		]);
	});

	test('counts instructions only when there are any', () => {
		expect(costText(run(1, 0))).toBe('1.00 ms');
		expect(costText(run(1, 0, { instructions: 12_300 }))).toBe('1.00 ms · ~12.3k instructions');
	});
});
