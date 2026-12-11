import { createSignal } from 'solid-js';

import table from './zones.toml';

export const DISCORD_ZONES = table.zones as readonly string[];

const [zone, setZone] = createSignal(Intl.DateTimeFormat().resolvedOptions().timeZone);

/**
 * The time zone the phone shows timestamps in, from Phoenix's tzdb.bin zone list.
 * @returns The IANA zone name.
 */
export function phoneZone(): string {
	return zone();
}

/**
 * Moves the phone to another time zone.
 * @param next The IANA zone name.
 */
export function setPhoneZone(next: string) {
	setZone(next);
}
