import { expect, test } from 'bun:test';

import type { PhoenixNode } from '~/playground/engine/preview';
import { withOpenVoicePanel } from '~/playground/sim/voice-panel';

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
