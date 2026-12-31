import { expect, test } from 'bun:test';

import { EditHistory, samePlugin, type EditState } from '~/studio/edit-history';

function editor(source = 'a') {
	let state: EditState = { source, files: {}, media: [], positions: {}, path: 'main.lua' };
	let time = 0;
	const history = new EditHistory(
		() => state,
		{ same: samePlugin },
		() => time,
	);

	return {
		history,
		text: () => state.source,
		wait: (ms: number) => (time += ms),
		write: (next: string, burst?: string) =>
			history.change({ label: next, burst }, () => (state = { ...state, source: next })),
		restore: (to: EditState | undefined) => to && (state = to),
	};
}

test('changes step back and forward in order', () => {
	const { history, text, write, restore } = editor();

	write('b');
	write('c');
	restore(history.undo());
	expect(text()).toBe('b');
	restore(history.undo());
	expect(text()).toBe('a');
	expect(history.undo()).toBeUndefined();
	restore(history.redo());
	restore(history.redo());
	expect(text()).toBe('c');
	expect(history.redo()).toBeUndefined();
	expect(history.past.map((step) => step.label)).toEqual(['b', 'c']);
});

test('quick typing undoes together and a pause starts a new step', () => {
	const { history, text, write, wait, restore } = editor('');

	for (const typed of ['h', 'hi']) {
		write(typed, 'type');
		wait(100);
	}

	wait(2000);
	write('hi!', 'type');
	expect(history.past).toHaveLength(2);
	restore(history.undo());
	expect(text()).toBe('hi');
	restore(history.undo());
	expect(text()).toBe('');
});

test('a new change drops what was undone, and no change adds no step', () => {
	const { history, write, restore } = editor();

	write('b');
	restore(history.undo());
	write('a');
	expect(history.future).toHaveLength(1);
	write('z');
	expect(history.future).toHaveLength(0);
	history.clear();
	expect(history.past).toHaveLength(0);
});
