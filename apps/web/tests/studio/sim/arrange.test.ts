import { describe, expect, test } from 'bun:test';

import type { ScreenNode } from '~/studio/engine/phone';

import {
	asArranged,
	draggedProps,
	handlesOf,
	movedMargin,
	parentOf,
	setArranged,
	wantsOf,
} from '~/studio/sim/arrange';

function node(id: number, props: ScreenNode['props'], children: ScreenNode[] = []): ScreenNode {
	return { id, kind: 'view', props, children };
}

describe('arranging elements', () => {
	test('moves by the margin on the side the parent packs from', () => {
		const by = { x: 12, y: -3 };

		expect(movedMargin(undefined, by, {}, false)).toEqual([12, -3, 0, 0]);
		expect(movedMargin([1, 2, 3, 4], by, { justify: 'end' }, true)).toEqual([1, -1, -9, 4]);
		expect(movedMargin(4, by, { align: 'center' }, false)).toEqual([16, 1, -8, 4]);
	});

	test('stays inside the margin the API allows', () => {
		expect(movedMargin(0, { x: 900, y: -900 }, {}, false)).toEqual([64, -64, 0, 0]);
	});

	test('resizes only the dragged sides', () => {
		const view = node(1, {});
		const size = { width: 40, height: 20 };
		const by = { x: 10, y: 5 };

		expect(draggedProps(view, size, 'right', by, undefined)).toEqual({ width: 50 });
		expect(draggedProps(view, size, 'corner', by, undefined)).toEqual({
			width: 50,
			height: 25,
		});
	});

	test('scales text by its height', () => {
		const text: ScreenNode = { ...node(1, { fontSize: 16 }), kind: 'text' };

		expect(
			draggedProps(text, { width: 40, height: 20 }, 'corner', { x: 0, y: 10 }, undefined),
		).toEqual({ fontSize: 24 });
		expect(handlesOf(text)).toEqual(['corner']);
	});

	test('offers no handle on a side that fills its parent', () => {
		expect(handlesOf(node(1, { width: 'fill' }))).toEqual(['bottom']);
	});

	test('writes only what changed', () => {
		expect(wantsOf({ margin: [1, 2, 3, 4] }, { margin: [9, 2, 3, 4] })).toEqual([
			{ kind: 'edge', edge: 0, value: 9 },
		]);
		expect(wantsOf({ width: 40 }, { width: 40, height: 12 })).toEqual([
			{ kind: 'number', field: 'height', value: 12 },
		]);
	});

	test('shows the held element where it is dragged and leaves the rest alone', () => {
		const other = node(3, {});
		const tree = node(1, {}, [node(2, { width: 4 }), other]);
		setArranged({ node: 2, props: { width: 9 } });
		const shown = asArranged(tree);
		setArranged(null);

		expect(shown.children[0]!.props.width).toBe(9);
		expect(shown.children[1]).toBe(other);
		expect(parentOf(tree, 3)?.id).toBe(1);
	});
});
