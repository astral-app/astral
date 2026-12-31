import { expect, test } from 'bun:test';

import { arrivedIn, ButtonHistory, type Button, type Layout } from '~/studio/judge/moved-buttons';

const PAGE = 1;
const POINT = { x: 50, y: 70 };

function button(id: number, name: string, top: number): Button {
	return { id, name, box: { left: 0, top, right: 100, bottom: top + 40 } };
}

const early = [button(1, 'Delete', 10), button(2, 'Reply', 60)];
const late = [button(1, 'Delete', 60), button(2, 'Reply', 110)];

function watched(before: Button[], after: Button[], at = 200): ButtonHistory {
	const history = new ButtonHistory();

	history.changed(PAGE, { at: 0, before, after: before, arrived: [] });
	history.changed(PAGE, { at, before, after, arrived: [9] });

	return history;
}

test('a row that arrives just before the tap puts another button under the finger', () => {
	const moved = watched(early, late).tapped(PAGE, 1, POINT, 380, late);

	expect(moved?.aimed.name).toBe('Reply');
	expect(moved?.hit.name).toBe('Delete');
	expect(moved?.late).toBe(180);
	expect(moved?.arrived).toEqual([9]);
});

test('reserved space, a patient person and a new screen are left alone', () => {
	expect(watched(early, early).tapped(PAGE, 2, POINT, 380, early)).toBeUndefined();
	expect(watched(early, late).tapped(PAGE, 1, POINT, 900, late)).toBeUndefined();
	expect(watched(early, late).tapped(PAGE + 1, 1, POINT, 380, late)).toBeUndefined();
});

test('what the person scrolled or opened with a tap is not the fault of the addon', () => {
	const scrolled = [button(1, 'Delete', 60), button(2, 'Reply', 110)];
	const history = watched(early, early);

	expect(history.tapped(PAGE, 1, POINT, 380, scrolled)).toBeUndefined();

	history.changed(PAGE, { at: 400, before: early, after: late, arrived: [9] });

	expect(history.tapped(PAGE, 1, POINT, 560, late)).toBeUndefined();
});

test('new rows and rows of another height are what arrived', () => {
	const node = (id: number, children: object[] = []) => ({
		id,
		kind: 'view',
		props: {},
		children,
	});
	const layout = (tree: object, heights: number[]) =>
		({
			tree,
			frames: Object.fromEntries(
				heights.map((height, index) => [index ? `${index - 1}` : '', [0, 0, 10, height]]),
			),
		}) as unknown as Layout;

	const before = layout(node(1, [node(2), node(3)]), [100, 20, 20]);
	const after = layout(node(1, [node(4), node(2), node(3)]), [100, 30, 20, 25]);

	expect(arrivedIn(before, after)).toEqual([4, 3]);
});
