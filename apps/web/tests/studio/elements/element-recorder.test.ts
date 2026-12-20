import { describe, expect, test } from 'bun:test';

import type { JsonObject } from '~/json';
import type { ScreenNode } from '~/studio/engine/phone';
import {
	elementBranches,
	elementSelector,
	recordElements,
	type RecordedElement,
} from '~/studio/elements/element-recorder';

function node(
	id: number,
	kind: string,
	element: string | null,
	children: ScreenNode[] = [],
): ScreenNode {
	const props: JsonObject = element ? { accessibilityId: element } : {};

	return { id, kind, props, children };
}

const SCREEN = node(1, 'stack', 'launch-pad', [
	node(2, 'view', null, [
		node(3, 'stack', 'main-screen', [node(4, 'text', null), node(5, 'view', 'chat-input')]),
	]),
	node(6, 'view', 'activity-panel-layer'),
]);

describe('element recorder', () => {
	test('records every ID with the IDs around it', () => {
		const recorded = new Map<string, RecordedElement>();

		expect(recordElements(recorded, SCREEN, 'chat')).toBe(true);
		expect([...recorded.keys()].toSorted()).toEqual([
			'activity-panel-layer',
			'chat-input',
			'launch-pad',
			'main-screen',
		]);
		expect(elementSelector(recorded.get('chat-input')!)).toBe(
			'launch-pad > main-screen > chat-input',
		);
	});

	test('counts repeats and notes new routes', () => {
		const recorded = new Map<string, RecordedElement>();

		recordElements(recorded, SCREEN, 'chat');
		expect(recordElements(recorded, SCREEN, 'chat')).toBe(false);
		expect(recordElements(recorded, SCREEN, 'settings')).toBe(true);
		expect(recorded.get('main-screen')).toMatchObject({
			seen: 3,
			routes: ['chat', 'settings'],
		});
	});

	test('prunes the screen to the nodes that carry an ID', () => {
		const [root] = elementBranches(SCREEN);

		expect(root.id).toBe('launch-pad');
		expect(root.children.map((branch) => branch.id)).toEqual([
			'main-screen',
			'activity-panel-layer',
		]);
		expect(root.children[0].children.map((branch) => branch.node)).toEqual([5]);
	});
});
