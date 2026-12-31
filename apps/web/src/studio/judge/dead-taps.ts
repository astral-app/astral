import type { DeadTap } from '~/studio/engine/rust/phone-judge-dead-taps.gen';
import type { Guarded } from '~/studio/engine/rust/phone-judge-guard.gen';
import type { Session } from '~/studio/session';

import { lineOfByte, lineOfCall } from './source-place';
import { tryOut } from './trials';
import type { Check, Judged, Verdict } from './verdict';

const SECOND_MS = 1000;

function requests(sent: DeadTap['sent']): string {
	return sent.map(({ method, address }) => `${method} ${address}`).join(', ');
}

/**
 * Says which buttons left a person without a sign.
 * @param taps The buttons that showed nothing in time.
 * @param source The addon's main.lua.
 * @returns A finding for each button, the ones that sent something twice first.
 */
export function deadTapVerdicts(taps: DeadTap[], source: string): Verdict[] {
	return taps
		.toSorted((one, other) => other.repeated.length - one.repeated.length)
		.map(({ label, deeds, offset, line, waited_ms, sent, repeated }) => {
			const isDouble = repeated.length > 0;

			return {
				about: label,
				title: `${label}: no sign for ${waited_ms / SECOND_MS} s.${isDouble ? ' A second tap sent it again' : ''}`,
				detail: isDouble
					? `People press again when nothing happens. Both taps sent ${requests(repeated)}.`
					: `The tap sent ${requests(sent)}, but nothing changed, buzzed or sounded. Show at once that it is working.`,
				soft: !isDouble,
				line:
					(line === null ? undefined : lineOfCall(line)) ??
					(offset === null ? undefined : lineOfByte(source, offset)),
				replay: isDouble ? [...deeds, deeds.at(-1)!] : deeds,
			};
		});
}

async function run(session: Session, patience = 1): Promise<Judged> {
	const { control, source } = session;
	const { buttons, found } = await tryOut(session, {
		kind: 'dead_taps',
		patience_ms: patience * SECOND_MS,
	});
	const verdicts = await Promise.all(
		deadTapVerdicts(found, source).map(async (verdict) => {
			const guarded =
				verdict.line === undefined
					? null
					: ((await control.phone.tool('phone_judge', {
							command: 'tap_once',
							source,
							line: verdict.line,
						})) as Guarded | null);

			return {
				...verdict,
				remedies: guarded
					? [{ label: 'Say it is working and ignore more taps', source: guarded.source }]
					: [],
			};
		}),
	);

	return {
		verdicts,
		summary: `${buttons} ${buttons === 1 ? 'button was' : 'buttons were'} pressed while every server was slow. None of its requests was really sent.`,
	};
}

/** Finds buttons that seem dead after a tap, so people press them again. */
export const deadTapCheck: Check = {
	id: 'dead-taps',
	name: 'Buttons that seem dead',
	about: "Presses each of the addon's buttons on a slow network and looks for anything a person would see, hear or feel. If nothing comes, it presses again and compares what was sent.",
	busy: 'Pressing…',
	amount: { label: 'Seconds to wait for a sign', usual: 1, least: 0.5, most: 5, step: 0.5 },
	run,
};
