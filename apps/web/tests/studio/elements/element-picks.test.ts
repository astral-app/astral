import { expect, test } from 'bun:test';

import type { ScreenNode } from '~/studio/engine/phone';

import { elementName, isLasting, pickedElements } from '~/studio/elements/element-picks';

let next = 0;

function node(id: string | undefined, ...children: ScreenNode[]): ScreenNode {
	next += 1;

	return {
		id: next,
		kind: 'view',
		props: id ? { accessibilityId: id } : {},
		children,
	} as unknown as ScreenNode;
}

test('a tap offers the element there and those around it, smallest first', () => {
	const icon = node(undefined);
	const screen = node(
		'chat-body',
		node('composer', node('composer.gift', icon), node('composer.expressions')),
	);

	expect(pickedElements(screen, icon.id).map(({ id, exact }) => [id, exact])).toEqual([
		['composer.gift', true],
		['composer', true],
		['chat-body', true],
	]);
	expect(pickedElements(screen, -1)).toEqual([]);
});

test('one message stands for every message', () => {
	const content = node('message.content:1585807804952744182');
	const [first] = pickedElements(node('message-row', content), content.id);

	expect(first).toMatchObject({ id: 'message.content:', exact: false });
	expect(elementName(first.id)).toBe('Message content');
});

test('names that last come before texts Discord translates, and addons stay out', () => {
	const button = node('Record Voice Message', node('astral.tap.1:forum:'));
	const screen = node('composer', button);

	expect(pickedElements(screen, button.children[0].id).map(({ id }) => id)).toEqual([
		'composer',
		'Record Voice Message',
	]);
	expect(
		['you_bar_profile_button', 'channel.details', 'Mute', 'message.author:'].map(isLasting),
	).toEqual([true, true, false, true]);
});
