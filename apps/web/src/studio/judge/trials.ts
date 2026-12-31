import type * as rust from '~/studio/engine/rust/phone-judge-trial.gen';
import type { Session } from '~/studio/session';

import { onSparePhone } from './spare-phone';

const BATCH_MS = 250;
const MOST_AT_ONCE = 100;

type Kind = rust.Trial['kind'];

/** What a trial of one kind found. */
export type Tried<K extends Kind> = Extract<rust.Tried, { kind: K }>;

/**
 * Tries the addon on a second phone until everything was tried.
 * @param session The session with the addon.
 * @param trial What to try.
 * @returns What was found.
 */
export function tryOut<K extends Kind>(
	session: Session,
	trial: Extract<rust.Trial, { kind: K }>,
): Promise<Tried<K>> {
	const { control } = session;

	return onSparePhone(control, async (phone) => {
		let found = (await phone.tool('phone_judge', {
			command: 'try',
			addon: control.addonId,
			trial,
		})) as Tried<K>;
		let steps = 1;

		while (!found.done) {
			const begun = performance.now();

			found = (await phone.tool('phone_judge', { command: 'go_on', steps })) as Tried<K>;

			const each = (performance.now() - begun) / steps;

			steps = Math.max(1, Math.min(MOST_AT_ONCE, steps * 2, Math.floor(BATCH_MS / each)));
		}

		return found;
	});
}
