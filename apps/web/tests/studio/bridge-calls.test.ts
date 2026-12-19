import { describe, expect, test } from 'bun:test';

import type { ScreenNode } from '~/studio/engine/phone';

import {
	inputEntry,
	keepEntries,
	matchingEntries,
	newerCalls,
	opsEntry,
	platformEntry,
	type BridgeChannel,
} from '~/studio/debugging/bridge-calls';
import { drawnNodes, renderOps } from '~/studio/debugging/render-ops';

const ALL = new Set<BridgeChannel>(['invoke', 'applyOps', 'platform']);

const node = (id: number, props: ScreenNode['props'], children: ScreenNode[] = []): ScreenNode => ({
	id,
	kind: 'View',
	props,
	children,
});

describe('bridge inspector', () => {
	test('keeps only platform calls newer than the last one seen', () => {
		const calls = [1, 2, 3].map((id) => ({ id, method: 'A', detail: 'A', reply: 'done' }));

		expect(newerCalls(2, calls).map((call) => call.id)).toEqual([3]);
	});

	test('diffs two frames into create, update and remove ops', () => {
		const before = drawnNodes(node(1, {}, [node(2, { text: 'a' }), node(3, {})]));
		const after = drawnNodes(
			node(1, {}, [node(2, { text: 'b' }), node(4, { accessibilityId: 'new' })]),
		);
		const ops = renderOps(before, after);

		expect(ops.map((op) => `${op.op}:${op.node}`).toSorted()).toEqual([
			'create:4',
			'remove:3',
			'update:2',
		]);
		expect(ops.find((op) => op.node === 2)?.props).toEqual(['text']);
		expect(ops.find((op) => op.node === 4)?.label).toBe('new');
	});

	test('filters by node id, text and channel', () => {
		const ops = renderOps(drawnNodes(node(1, {})), drawnNodes(node(1, { text: 'x' })));
		const entries = keepEntries(
			[],
			[
				inputEntry({ kind: 'tap', nodes: [7, 1] }, 1, 1),
				opsEntry(ops, 2, 2),
				platformEntry(
					{
						id: 1,
						method: 'SetCutout',
						detail: 'SetCutout { visible: true }',
						reply: 'true',
					},
					3,
				),
			],
		);

		expect(matchingEntries(entries, '#7', ALL).map((entry) => entry.channel)).toEqual([
			'invoke',
		]);
		expect(matchingEntries(entries, '#1', ALL).map((entry) => entry.channel)).toEqual([
			'invoke',
			'applyOps',
		]);
		expect(matchingEntries(entries, 'cutout', ALL).map((entry) => entry.channel)).toEqual([
			'platform',
		]);
		expect(matchingEntries(entries, '', new Set<BridgeChannel>(['applyOps']))).toHaveLength(1);
		expect(opsEntry(ops, 2, 2).title).toBe('1 update');
	});
});
