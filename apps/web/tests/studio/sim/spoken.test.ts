import { expect, test } from 'bun:test';

import type { JsonObject } from '../../../src/json';
import type { ScreenNode } from '../../../src/studio/engine/phone';
import { placeAfter } from '../../../src/studio/sim/phone-focus';
import {
	piecesOf,
	saidBy,
	spokenAttributes,
	spokenField,
	spokenOf,
	wordsIn,
} from '../../../src/studio/sim/spoken';

let nextId = 1;

function node(kind: string, props: JsonObject = {}, children: ScreenNode[] = []): ScreenNode {
	return { id: nextId++, kind, props, children };
}

function text(words: string, props: JsonObject = {}): ScreenNode {
	return node('text', { text: words, ...props });
}

function attributes(tree: ScreenNode, target: ScreenNode, taps: number[] = []) {
	return spokenAttributes(saidBy(spokenOf(tree, { taps, holds: [] }), target));
}

test('a button says its label, or else the words inside it', () => {
	const labelled = node('view', { role: 'button', accessibilityLabel: 'Send' }, [text('icon')]);
	const plain = node('view', { role: 'button' }, [text('Add'), text('Friend')]);
	const tree = node('view', {}, [labelled, plain]);

	expect(attributes(tree, labelled)).toMatchObject({ role: 'button', 'aria-label': 'Send' });
	expect(attributes(tree, plain)).toMatchObject({ 'aria-label': 'Add, Friend', tabindex: '-1' });
	expect(attributes(tree, plain.children[0]!)['aria-hidden']).toBe('true');
});

test('a view that only answers a press is a button and a text beside it is read as text', () => {
	const row = node('view', {}, [text('general')]);
	const title = text('Channels');
	const tree = node('view', {}, [title, row]);

	expect(attributes(tree, row, [row.id])).toMatchObject({
		role: 'button',
		'aria-label': 'general',
	});
	expect(attributes(tree, title, [row.id]).tabindex).toBeUndefined();
	expect(attributes(tree, title, [row.id])['aria-hidden']).toBeUndefined();
});

test('a view behind buttons is no button itself, unless it can be held', () => {
	const inside = node('view', { role: 'button', accessibilityLabel: 'Inside' });
	const backdrop = node('view', {}, [inside]);
	const spoken = (holds: number[]) =>
		saidBy(spokenOf(backdrop, { taps: [backdrop.id, inside.id], holds }), backdrop);

	expect(spoken([])?.stop).toBeUndefined();
	expect(spoken([backdrop.id])).toMatchObject({ role: 'button', name: 'Inside' });
});

test('states reach the roles that can carry them', () => {
	const toggle = node('view', { role: 'switch', accessibilityChecked: false });
	const tab = node('view', { role: 'tab', accessibilitySelected: true });
	const row = node('view', {
		role: 'button',
		accessibilitySelected: true,
		accessibilityDisabled: true,
		accessibilityHint: 'Opens it',
	});
	const slider = node('slider', { value: 2, steps: 5 });
	const tree = node('view', {}, [toggle, tab, row, slider]);

	expect(attributes(tree, toggle)).toMatchObject({ role: 'switch', 'aria-checked': 'false' });
	expect(attributes(tree, tab)).toMatchObject({ role: 'tab', 'aria-selected': 'true' });
	expect(attributes(tree, row)).toMatchObject({
		'aria-current': 'true',
		'aria-disabled': 'true',
		'aria-description': 'Opens it',
	});
	expect(attributes(tree, slider)).toMatchObject({
		role: 'slider',
		'aria-valuemax': '5',
		'aria-valuenow': '2',
	});
});

test('what a sheet covers and what is hidden is silent and out of reach', () => {
	const below = node('view', { role: 'button', accessibilityLabel: 'Below' });
	const field = node('input', { placeholder: 'Message' });
	const inside = node('view', { role: 'button', accessibilityLabel: 'Inside' });
	const quiet = node('view', { role: 'button', accessibilityHidden: true });
	const tree = node('view', {}, [
		node('view', {}, [below, field]),
		node('sheet', {}, [inside, quiet]),
	]);
	const spoken = spokenOf(tree, { taps: [], holds: [] });

	expect(attributes(tree, below)).toMatchObject({ 'aria-hidden': 'true', tabindex: undefined });
	expect(spokenField(saidBy(spoken, field)).tabindex).toBe('-1');
	expect(attributes(tree, inside).tabindex).toBe('-1');
	expect(attributes(tree, quiet)['aria-hidden']).toBe('true');
});

test('only the page a navigator shows speaks, and a field says its placeholder', () => {
	const old = node('view', { role: 'button', accessibilityLabel: 'Old' });
	const field = node('input', { placeholder: 'Message' });
	const tree = node('navigator', {}, [old, node('view', {}, [field])]);
	const spoken = spokenOf(tree, { taps: [], holds: [] });

	expect(attributes(tree, old)['aria-hidden']).toBe('true');
	expect(spokenField(saidBy(spoken, field))).toMatchObject({
		'aria-label': 'Message',
		tabindex: '0',
	});
});

test('a screen without a phone behind it adds nothing', () => {
	const shown = Object.values(spokenAttributes(saidBy(undefined, text('Hello'))));

	expect(shown.every((value) => value === undefined)).toBe(true);
});

test('links in a text are pieces of their own', () => {
	const linked = text('', { spans: [{ text: 'See ' }, { text: 'this', link: 'https://a.b' }] });

	expect(piecesOf(linked)).toEqual([
		{ text: 'See ', link: undefined },
		{ text: 'this', link: 'https://a.b' },
	]);
	expect(piecesOf(text('Hi', { accessibilityLabel: 'Hello' }))).toEqual([{ text: 'Hello' }]);
	expect(wordsIn(linked)).toBe('See this');
});

test('arrows, Home and End move between stops and stay inside them', () => {
	expect(placeAfter('ArrowDown', -1, 3)).toBe(0);
	expect(placeAfter('ArrowRight', 2, 3)).toBe(2);
	expect(placeAfter('ArrowUp', 0, 3)).toBe(0);
	expect(placeAfter('End', 0, 3)).toBe(2);
	expect(placeAfter('Home', 2, 3)).toBe(0);
	expect(placeAfter('a', 1, 3)).toBeUndefined();
	expect(placeAfter('End', -1, 0)).toBeUndefined();
});
