import { describe, expect, test } from 'bun:test';

import { backEdge, backProgress } from '~/playground/back-gesture';

describe('back gesture', () => {
	test('starts from the left edge on iOS and either edge on Android', () => {
		expect(backEdge(4, 393, 'ios')).toBe('left');
		expect(backEdge(389, 393, 'ios')).toBeUndefined();
		expect(backEdge(389, 393, 'android')).toBe('right');
		expect(backEdge(200, 393, 'android')).toBeUndefined();
	});

	test('commits after a mostly horizontal swipe inward', () => {
		expect(backProgress('left', { x: 2, y: 300 }, { x: 38, y: 310 })).toBe(0.5);
		expect(backProgress('left', { x: 2, y: 300 }, { x: 120, y: 320 })).toBe(1);
		expect(backProgress('right', { x: 390, y: 300 }, { x: 300, y: 300 })).toBe(1);
		expect(backProgress('left', { x: 2, y: 300 }, { x: 30, y: 400 })).toBe(0);
		expect(backProgress('right', { x: 390, y: 300 }, { x: 395, y: 300 })).toBe(0);
	});
});
