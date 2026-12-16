import { expect, test } from 'bun:test';

import type { PhoenixNode } from '~/playground/engine/preview';
import { withOpenEmojiPicker, withOpenVoicePanel } from '~/playground/sim/resting';

test('rests the drawer and leaves the rest of the screen alone', () => {
	const drawer: PhoenixNode = {
		kind: 'stack',
		props: { accessibilityId: 'voice-panel-drawer', translateY: 586 },
		children: [],
	};
	const other: PhoenixNode = { kind: 'view', props: { translateY: 4 }, children: [] };
	const opened = withOpenVoicePanel({ kind: 'stack', props: {}, children: [drawer, other] });

	expect(opened.children.map(({ props }) => props.translateY)).toEqual([0, 4]);
});

test('opens the picker under the composer and marks the selected tab', () => {
	const pill: PhoenixNode = { kind: 'stack', props: {}, children: [] };
	const tab: PhoenixNode = {
		kind: 'view',
		props: {
			accessibilityId: 'xp-tabs-control:segment:0',
			accessibilitySelected: true,
			minWidth: 126,
		},
		children: [],
	};
	const slot: PhoenixNode = {
		kind: 'view',
		props: { accessibilityId: 'keyboard-slot', height: 0 },
		children: [],
	};
	const tabs: PhoenixNode = { kind: 'view', props: {}, children: [pill, tab] };
	const opened = withOpenEmojiPicker({ kind: 'stack', props: {}, children: [slot, tabs] });

	expect(opened.children[0]?.props.height).toBeGreaterThan(0);
	expect(opened.children[1]?.children[0]?.props.width).toBe(126);
});
