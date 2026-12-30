import type { LookAlike } from '~/studio/engine/rust/phone-judge-look-alikes.gen';
import type { Session } from '~/studio/session';

import { lineOfCall, lineOfByte } from './source-place';
import type { Check, Judged, Verdict } from './verdict';

const MOST_SHOWN = 6;
const OPAQUE = 0xff000000;
const INK_ON_TAG = '#ffffff';

function css(color: number): string {
	return `#${(color - OPAQUE).toString(16).padStart(6, '0')}`;
}

/**
 * Says which things on the screen wear colours that look the same.
 * @param found The pairs.
 * @param source The addon's main.lua.
 * @param plugin The addon's id.
 * @returns A finding for each pair of this addon's.
 */
export function lookAlikeVerdicts(found: LookAlike[], source: string, plugin: string): Verdict[] {
	return found
		.filter((pair) => pair.addon === plugin)
		.map(({ call, offset, names, colors, fills, nodes }) => ({
			about: names.join(' and '),
			title: `${names[0]} and ${names[1]} look the same here`,
			detail: `At this size, half of all people take ${css(colors[0])} and ${css(colors[1])} for one colour. astral.colors.distinct spreads colours apart and keeps each one once it is given.`,
			line: offset === null ? lineOfCall(call) : lineOfByte(source, offset),
			nodes,
			samples: names.map((text, index) => {
				const color = css(colors[index]!);

				return fills ? { text, color: INK_ON_TAG, background: color } : { text, color };
			}),
		}));
}

async function run(session: Session): Promise<Judged> {
	const { control, source } = session;
	const found = (await control.phone.tool('phone_judge', {
		command: 'look_alikes',
	})) as LookAlike[];
	const verdicts = lookAlikeVerdicts(found, source, control.addonId);

	return {
		verdicts: verdicts.slice(0, MOST_SHOWN),
		summary:
			verdicts.length === 0
				? 'The colours the addon gives to different things on this screen can be told apart.'
				: `${verdicts.length} ${verdicts.length === 1 ? 'pair looks' : 'pairs look'} the same on this screen.`,
	};
}

/** Finds names and tags whose colours differ in the code but not to the eye. */
export const lookAlikeCheck: Check = {
	id: 'look-alikes',
	name: 'Colours that look the same',
	about: 'Compares the colours the addon gives to names and tags on this screen, by how well people see colours on small marks.',
	busy: 'Comparing…',
	run,
};
