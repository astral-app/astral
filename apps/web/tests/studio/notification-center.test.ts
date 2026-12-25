import { beforeEach, describe, expect, test } from 'bun:test';

import { NotificationCenter, stacksOf } from '~/studio/notification-center';
import { notificationAge } from '~/studio/sim/notification-age';
import { movePhoneClock, phoneNow } from '~/studio/sim/phone-clock';

const MINUTE_MS = 60_000;
const delivered = () => Bun.sleep(5);

describe('notifications', () => {
	beforeEach(() => {
		movePhoneClock(0, 0);
	});

	test('those of one channel share a stack, the newest first', async () => {
		const center = new NotificationCenter();

		center.schedule({ title: 'Sol', id: 'message:1', group: 'chat', body: 'one' }, 0);
		center.schedule({ title: 'Addon', id: 'addon:1', body: 'alone' }, 0);
		center.schedule({ title: 'Sol', id: 'message:2', group: 'chat', body: 'two' }, 0);
		await delivered();

		expect(
			stacksOf(center.posted).map((stack) => stack.notifications.map((shown) => shown.body)),
		).toEqual([['two', 'one'], ['alone']]);
	});

	test('reading a channel takes only its notifications away', async () => {
		const center = new NotificationCenter();

		center.schedule({ title: 'Sol', id: 'message:1', group: 'chat' }, 0);
		center.schedule({ title: 'Sol', id: 'message:2', group: 'other' }, 0);
		await delivered();
		center.dismiss({ prefix: 'message:', group: 'chat' });

		expect(center.posted.map((shown) => shown.name)).toEqual(['message:2']);
	});

	test('their age follows the clock of the phone', async () => {
		const center = new NotificationCenter();

		movePhoneClock(5 * MINUTE_MS, 0);
		center.schedule({ title: 'Sol', id: 'message:1' }, 0);
		await delivered();
		const at = center.posted[0]?.at ?? 0;

		expect(notificationAge(at, phoneNow())).toBe('now');
		movePhoneClock(5 * MINUTE_MS, 3 * MINUTE_MS);
		expect(notificationAge(at, phoneNow())).toContain('3');
		movePhoneClock(5 * MINUTE_MS, 130 * MINUTE_MS);
		expect(notificationAge(at, phoneNow())).toContain('2');
	});
});
