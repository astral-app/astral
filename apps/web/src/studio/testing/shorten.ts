import type { PhoneControl } from '~/studio/phone-control';
import type * as shorten from '~/studio/engine/rust/phone-hunt-shorten.gen';

import type { Crash } from './hunt';

/** A failing addon and how much of its code is left. */
export type Shortened = shorten.Shortened;

const BATCH_MS = 250;
const MOST_AT_ONCE = 200;

/**
 * Leaves code out of the addon, on a phone nobody sees, as long as it still fails the same way.
 * @param control The phone control whose addon fails.
 * @param crash How it fails.
 * @param report Receives what is left after each batch and answers whether to go on.
 */
export async function shortenAddon(
	control: PhoneControl,
	crash: Crash,
	report: (left: Shortened) => boolean,
) {
	const { phone, plugin } = await control.spare();

	try {
		let left = (await phone.tool('phone_hunt', {
			command: 'shorten',
			plugin,
			attempt: crash.attempt,
		})) as Shortened;
		let tries = 1;

		while (report(left) && !left.done) {
			const begun = performance.now();

			left = (await phone.tool('phone_hunt', {
				command: 'shorten_more',
				tries,
			})) as Shortened;

			const each = (performance.now() - begun) / tries;

			tries = Math.max(1, Math.min(MOST_AT_ONCE, tries * 2, Math.floor(BATCH_MS / each)));
		}
	} finally {
		phone.stop();
	}
}
