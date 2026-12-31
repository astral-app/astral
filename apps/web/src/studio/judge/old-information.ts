import type { Old } from '~/studio/engine/rust/phone-judge-old-information.gen';
import type { Session } from '~/studio/session';
import { describeDeed } from '~/studio/testing/hunt';

import { lineOfByte } from './source-place';
import { tryOut } from './trials';
import type { Check, Judged, Verdict } from './verdict';

function remedyText({ changes_each_time, remedy }: Old): string {
	if (changes_each_time) {
		return 'It is different every time it is drawn, though nothing happened. Discord draws again whenever it likes, so a function that draws should not count, choose at random or change anything.';
	}

	if (remedy === null) {
		return 'No refresh brings it up to date. It changes only when Discord makes the element again.';
	}

	const call =
		remedy.kind === 'everything'
			? 'astral.ui.refresh()'
			: `astral.ui.refresh({ ${remedy.target} = ${JSON.stringify(remedy.value)} })`;

	return `Calling ${call} after the change brings it up to date.`;
}

/**
 * Says which parts of an addon differ after the same screen is drawn again.
 * @param found The parts.
 * @param source The addon's main.lua.
 * @returns A finding for each part.
 */
export function oldInformationVerdicts(found: Old[], source: string): Verdict[] {
	return found.map((old) => {
		const place = old.element || 'the screen';
		const last = old.deeds.at(-1);
		const when = last === undefined ? 'from the start' : `after: ${describeDeed(last)}`;

		return {
			about: `${place} ${old.property ?? ''}`.trim(),
			title: old.changes_each_time
				? `${place} changes every time it is drawn`
				: `${place} is out of date ${when}`,
			detail: `It shows ${old.shows}, and ${old.drawn_again} when the screen is drawn again${old.property === null ? '' : ` (${old.property})`}. ${remedyText(old)}`,
			soft: old.changes_each_time,
			line: old.offset === null ? undefined : lineOfByte(source, old.offset),
			replay: old.deeds,
		};
	});
}

async function run(session: Session): Promise<Judged> {
	const { screens, tried, found } = await tryOut(session, { kind: 'old_information' });

	return {
		verdicts: oldInformationVerdicts(found, session.source),
		summary: `${tried} things happened on ${screens} screens. Every difference was seen twice, the second time after waiting for slow answers.`,
	};
}

/** Finds parts that keep showing something old because the addon did not ask for a refresh. */
export const oldInformationCheck: Check = {
	id: 'old-information',
	name: 'Old information on the screen',
	about: 'Lets things happen on every screen, draws the screen again after each and compares. This runs the functions that draw once more than usual, so one that changes something is found as well.',
	busy: 'Drawing again…',
	run,
};
