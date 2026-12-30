import { expect, test } from 'bun:test';

import { localZone } from '../../../src/studio/discord-data/zone-changes';

const HOUR = 3600;

function offsetAt(zone: string, moment: string): number | undefined {
	return localZone(zone).changes.findLast(([from]) => from <= Date.parse(moment))?.[1];
}

test('a zone with summer time lists each change to the second', () => {
	expect(localZone('Europe/Berlin').changes).toContainEqual([
		Date.UTC(2026, 2, 29, 1),
		2 * HOUR,
	]);
	expect(localZone('Europe/Berlin').changes).toContainEqual([Date.UTC(2026, 9, 25, 1), HOUR]);
	expect(offsetAt('America/New_York', '2026-01-15T12:00:00Z')).toBe(-5 * HOUR);
	expect(offsetAt('America/New_York', '2026-07-15T12:00:00Z')).toBe(-4 * HOUR);
});

test('a zone without summer time keeps its offset', () => {
	expect(localZone('Asia/Tokyo').changes).toEqual([[0, 9 * HOUR]]);
	expect(localZone('UTC').changes).toEqual([[0, 0]]);
	expect(offsetAt('Asia/Kolkata', '2026-07-15T12:00:00Z')).toBe(5.5 * HOUR);
});

test('every offset agrees with the wall clock the browser shows', () => {
	for (const zone of ['Africa/Casablanca', 'Australia/Lord_Howe', 'America/St_Johns']) {
		for (let month = 0; month < 24; month += 1) {
			const moment = new Date(Date.UTC(2025, month, 11, 5, 30));
			const shown = Date.parse(
				`${moment.toLocaleString('sv-SE', { timeZone: zone }).replace(' ', 'T')}Z`,
			);

			expect(offsetAt(zone, moment.toISOString())).toBe((shown - moment.getTime()) / 1000);
		}
	}
});
