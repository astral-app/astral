import { describe, expect, test } from 'bun:test';

import { hookHints } from '~/playground/sim/hook-hints';

describe('hookHints', () => {
	test('puts the insert at the nearest id first, then hooks matching its words', () => {
		const apis = hookHints('text', 'message-author').map((hint) => hint.api);

		expect(apis).toEqual([
			'astral.ui.insert',
			'astral.ui.decorate',
			'astral.ui.message_action',
			'astral.ui.message_background',
			'astral.ui.text_transform',
		]);
	});

	test('offers only the kind hooks when no id is above the node', () => {
		expect(hookHints('image', undefined).map((hint) => hint.api)).toEqual([
			'astral.ui.image_rewrite',
		]);
	});
});
