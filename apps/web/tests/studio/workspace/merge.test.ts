import { expect, test } from 'bun:test';

import { mergeStates } from '~/studio/workspace/merge';
import type { CloudState } from '~/studio/workspace/projects';

type Addons = Record<string, number>;

function state(projects: Record<string, [number, Addons]>, deleted: Addons = {}): CloudState {
	return {
		collections: Object.entries(projects).map(([id, [updated, addons]]) => ({
			id,
			name: id,
			expanded: true,
			updated,
			plugins: Object.entries(addons).map(([addon, at]) => ({
				id: addon,
				name: addon,
				source: `${addon}@${at}`,
				updated: at,
			})),
		})),
		deleted,
	};
}

function shape({ collections }: CloudState) {
	return Object.fromEntries(
		collections.map(({ id, plugins }) => [id, plugins.map(({ source }) => source)]),
	);
}

const now = Date.now();

test('the newest version of every addon is kept', () => {
	const ours = state({ p: [now, { a: now + 2, b: now }] });
	const theirs = state({ p: [now, { a: now, b: now + 1, c: now }], q: [now, {}] });

	expect(shape(mergeStates(ours, theirs))).toEqual({
		p: [`a@${now + 2}`, `b@${now + 1}`, `c@${now}`],
		q: [],
	});
});

test('a moved addon is in one project only', () => {
	const ours = state({ p: [now, { a: now }], q: [now, {}] });
	const theirs = state({ p: [now, {}], q: [now + 1, { a: now + 1 }] });
	const moved = { p: [], q: [`a@${now + 1}`] };

	expect(shape(mergeStates(ours, theirs))).toEqual(moved);
	expect(shape(mergeStates(theirs, ours))).toEqual(moved);
});

test('a deleted addon stays gone unless it changed later', () => {
	const ours = state({ p: [now, {}] }, { a: now + 1, b: now + 1 });
	const theirs = state({ p: [now, { a: now, b: now + 2 }] });

	expect(shape(mergeStates(ours, theirs))).toEqual({ p: [`b@${now + 2}`] });
	expect(shape(mergeStates(theirs, ours))).toEqual({ p: [`b@${now + 2}`] });
});

test('the order comes from the project that changed last', () => {
	const ours = state({ p: [now, { a: now, b: now }] });
	const theirs = state({ p: [now + 1, { b: now, a: now }] });

	expect(shape(mergeStates(ours, theirs))).toEqual({ p: [`b@${now}`, `a@${now}`] });
});

test('two copies changed in the same millisecond end up the same on both sides', () => {
	const ours = state({ p: [now, { a: now }] });
	const theirs = structuredClone(ours);

	theirs.collections[0].plugins[0].source = 'other';
	expect(shape(mergeStates(ours, theirs))).toEqual(shape(mergeStates(theirs, ours)));
});
