const SECOND_MS = 1000;
const PROBE_MS = 14 * 24 * 60 * 60 * SECOND_MS;
const LAST_MOMENT = Date.UTC(2050, 0);
const OFFSET = /([+-])(\d{2}):(\d{2})(?::(\d{2}))?/;

/** A time zone as the phone reads it: when its clocks change, and the seconds they are ahead of UTC from then on. */
export type LocalZone = { name: string; changes: [number, number][] };

const known = new Map<string, LocalZone>();

function offsetReader(zone: string): (moment: number) => number {
	const format = new Intl.DateTimeFormat('en-US', { timeZone: zone, timeZoneName: 'longOffset' });

	return (moment) => {
		const [, sign, hours, minutes, seconds] = OFFSET.exec(format.format(moment)) ?? [];
		const size = Number(hours ?? 0) * 3600 + Number(minutes ?? 0) * 60 + Number(seconds ?? 0);

		return sign === '-' ? -size : size;
	};
}

function changeBetween(
	offsetAt: (moment: number) => number,
	before: number,
	after: number,
): number {
	const earlier = offsetAt(before);
	let low = before / SECOND_MS;
	let high = after / SECOND_MS;

	while (high - low > 1) {
		const middle = Math.floor((low + high) / 2);

		if (offsetAt(middle * SECOND_MS) === earlier) {
			low = middle;
		} else {
			high = middle;
		}
	}

	return high * SECOND_MS;
}

function readZone(name: string): LocalZone {
	const offsetAt = offsetReader(name);
	const changes: LocalZone['changes'] = [[0, offsetAt(0)]];

	for (let probe = PROBE_MS; probe < LAST_MOMENT; probe += PROBE_MS) {
		if (offsetAt(probe) !== offsetAt(probe - PROBE_MS)) {
			const moment = changeBetween(offsetAt, probe - PROBE_MS, probe);

			changes.push([moment, offsetAt(moment)]);
		}
	}

	return { name, changes };
}

/**
 * Reads from the browser when a time zone's clocks change between 1970 and 2050.
 * @param name The IANA zone name.
 * @returns The zone with its changes in order.
 */
export function localZone(name: string): LocalZone {
	const zone = known.get(name) ?? readZone(name);

	known.set(name, zone);

	return zone;
}
