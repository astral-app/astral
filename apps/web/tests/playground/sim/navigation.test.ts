import { describe, expect, test } from 'bun:test';

import type { PhoenixNode } from '~/playground/engine/preview';
import {
	BACK,
	destinationOf,
	routeBehind,
	routeUnder,
	takesPress,
} from '~/playground/sim/navigation';

function node(props: PhoenixNode['props'], kind = 'view'): PhoenixNode {
	return { kind, props, children: [] };
}

const navigator = (previousRoute?: string) => ({ previousRoute, back: () => true });

describe('destinationOf', () => {
	test('goes back from a chat and from a screen whose back button has only a label', () => {
		expect(destinationOf(node({ accessibilityId: 'nav.back' }), 'tap')?.route).toBe(BACK);
		expect(
			destinationOf(node({ accessibilityLabel: 'Back', on: ['press'] }), 'tap')?.route,
		).toBe(BACK);
	});

	test('closes the emoji picker from the button that opened it', () => {
		const control = { accessibilityId: 'composer.expressions' };

		expect(destinationOf(node(control), 'tap')?.route).toBe('emoji');
		expect(destinationOf(node({ ...control, accessibilityExpanded: true }), 'tap')?.route).toBe(
			BACK,
		);
	});

	test('opens a channel, and a message menu only on a long press', () => {
		const row = node({ accessibilityId: 'message-row', rowActions: true });

		expect(destinationOf(node({ accessibilityId: 'navigation.channel:1' }), 'tap')).toEqual({
			route: 'chat',
			motion: 'push',
		});
		expect(destinationOf(row, 'tap')).toBeUndefined();
		expect(destinationOf(row, 'long')?.route).toBe('menu');
	});
});

describe('takesPress', () => {
	test('lets a press through layout containers and unnamed parts', () => {
		expect(takesPress(node({ accessibilityId: 'launch-pad-frame' }), 'tap')).toBe(false);
		expect(takesPress(node({ on: ['press'] }), 'tap')).toBe(false);
		expect(takesPress(node({ on: ['press'], accessibilityLabel: 'Invite' }), 'tap')).toBe(true);
		expect(takesPress(node({}, 'input'), 'tap')).toBe(true);
	});
});

describe('routeBehind', () => {
	test('returns a chat to the list it came from, or to the channels', () => {
		expect(routeBehind('chat', navigator('dms'))).toBeUndefined();
		expect(routeBehind('chat', navigator('settings'))).toBe('home');
		expect(routeBehind('chat', navigator())).toBe('home');
	});

	test('restores the previous screen elsewhere', () => {
		expect(routeBehind('members', navigator('chat'))).toBeUndefined();
		expect(routeBehind('members', navigator())).toBe('home');
	});
});

describe('routeUnder', () => {
	test('uncovers the list under a chat and the screen under a sheet, and nothing under a list', () => {
		expect(routeUnder('chat', navigator())).toBe('home');
		expect(routeUnder('chat', navigator('dms'))).toBe('dms');
		expect(routeUnder('settings', navigator('you'))).toBe('you');
		expect(routeUnder('home', navigator('chat'))).toBeUndefined();
		expect(routeUnder('members', navigator('chat'))).toBe('chat');
	});
});
