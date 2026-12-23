import { expect, test } from 'bun:test';

import type { PhoenixNode } from '../src/studio/engine/preview';
import { nodeName } from '../src/studio/sim/node-names';

function node(
	kind: string,
	props: PhoenixNode['props'] = {},
	children: PhoenixNode[] = [],
): PhoenixNode {
	return { kind, props, children };
}

const TREE = node('view', {}, [
	node('view', { accessibilityId: 'chat.input' }, [
		node('view', {}, [node('image', { uri: 'res://ic_mana_gift' })]),
		node('text', { spans: [{ text: 'Hello ' }, { text: 'there' }] }),
	]),
	node('stack'),
]);

test('nodes are named by id, text or icon', () => {
	expect(nodeName(TREE, '0')).toBe('view chat.input');
	expect(nodeName(TREE, '0.0.0')).toBe('image ic_mana_gift');
	expect(nodeName(TREE, '0.1')).toBe('text “Hello there”');
});

test('an unnamed node is named after what holds it', () => {
	expect(nodeName(TREE, '0.0')).toBe('view in chat.input');
	expect(nodeName(TREE, '1')).toBe('stack near the top');
	expect(nodeName(TREE, '')).toBe('the whole screen');
});
