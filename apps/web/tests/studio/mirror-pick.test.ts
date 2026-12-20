import { describe, expect, test } from 'bun:test';

import { hookLine, pickedView, screenFraction } from '~/studio/mirror-pick';

describe('hookLine', () => {
	const source = [
		'local fn start()',
		'\tastral.ui.insert("chat-input-*", { kind = "button" })',
		"\tastral.ui.press('guild-bar-favorites')",
		'end',
	].join('\n');

	test('finds the innermost identifier a line names', () => {
		expect(hookLine(source, ['guild-bar-favorites', 'guild-bar'])).toEqual({
			line: 3,
			identifier: 'guild-bar-favorites',
		});
	});

	test('matches prefix selectors and walks outwards', () => {
		expect(hookLine(source, ['send-button', 'chat-input-row'])).toEqual({
			line: 2,
			identifier: 'chat-input-row',
		});
	});

	test('answers nothing when no line names the view', () => {
		expect(hookLine(source, ['profile-header'])).toBeUndefined();
	});
});

describe('screenFraction', () => {
	const bounds = { left: 100, top: 50, width: 200, height: 400 };

	test('turns a click into fractions of the screen', () => {
		expect(screenFraction(bounds, 150, 150)).toEqual({ x: 0.25, y: 0.25 });
	});

	test('ignores clicks outside the screen', () => {
		expect(screenFraction(bounds, 90, 150)).toBeUndefined();
	});
});

describe('pickedView', () => {
	test('reads the phone reply', () => {
		expect(
			pickedView({
				identifier: 'send',
				label: 'Send',
				path: ['send', 'composer'],
				frame: [0.1, 0.9, 0.1, 0.05],
				kind: 'RCTView',
			}),
		).toEqual({
			identifier: 'send',
			label: 'Send',
			path: ['send', 'composer'],
			frame: [0.1, 0.9, 0.1, 0.05],
			kind: 'RCTView',
		});
	});

	test('rejects replies without a frame', () => {
		expect(pickedView({ identifier: 'send', path: [] })).toBeUndefined();
	});
});
