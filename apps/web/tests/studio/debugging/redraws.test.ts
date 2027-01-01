import { describe, expect, test } from 'bun:test';

import type { ActivityEntry, Redraw } from '~/studio/activity';
import { redrawReasons, redraws } from '~/studio/debugging/redraws';

const PLUGIN = 'studio.probe';

function call(id: number, line: string): ActivityEntry {
	return {
		kind: 'call',
		id,
		run: 1,
		plugin: PLUGIN,
		at: id,
		path: 'ui.refresh',
		arguments: [],
		line: `${PLUGIN}:${line}`,
	};
}

function redraw(id: number, from: number[], nodes: number[]): Redraw {
	return {
		kind: 'redraw',
		id,
		run: 0,
		plugin: PLUGIN,
		at: id,
		from: from[0] ?? 0,
		parts: 10,
		whole: true,
		nodes,
		asked: from.length,
		by: from.map((cause) => ({ plugin: PLUGIN, from: cause })),
	};
}

describe('why astral drew again', () => {
	const entries = [
		call(1, '3'),
		redraw(2, [1], [7]),
		call(3, '3'),
		call(4, '9'),
		redraw(5, [3, 4], []),
		redraw(6, [], [8, 9]),
	];

	test('counts redraws by the line that asked for them', () => {
		expect(redrawReasons(entries)).toEqual([
			{
				plugin: PLUGIN,
				label: 'astral.ui.refresh',
				line: 'line 3',
				times: 2,
				parts: 20,
				changed: 1,
			},
			{
				plugin: PLUGIN,
				label: 'astral.ui.refresh',
				line: 'line 9',
				times: 1,
				parts: 10,
				changed: 0,
			},
			{ plugin: '', label: 'astral itself', line: null, times: 1, parts: 10, changed: 2 },
		]);
	});

	test('looks only at the time asked for', () => {
		expect(redraws(entries, 5).map((entry) => entry.id)).toEqual([5, 6]);
		expect(redrawReasons(entries, 6)).toHaveLength(1);
	});
});
