import type { Guarded } from '~/studio/engine/rust/phone-judge-guard.gen';
import type { Movement, Movements, Way } from '~/studio/engine/rust/phone-judge-movement.gen';
import type { Session } from '~/studio/session';

import { lineOfByte } from './source-place';
import type { Check, Judged, Remedy, Verdict } from './verdict';

const WATCHED_MS = 6500;
const MOST_REMEDIES = 3;
const SECOND_MS = 1000;
const LINE = /:(\d+)$/;

const MOVES: Record<Way, string> = {
	slides: 'slides',
	turns: 'turns',
	grows: 'grows and shrinks',
	fades: 'fades in and out',
};

function sentence(movement: Movement, reduced: boolean): string {
	const moves = movement.ways.map((way) => MOVES[way]).join(' and ') || 'moves';

	return reduced
		? `This ${moves} although the person asked for less motion`
		: `This ${moves} for longer than five seconds beside other content`;
}

function lineOf(movement: Movement, source: string): number | undefined {
	if (movement.offset !== null) {
		return lineOfByte(source, movement.offset);
	}

	const [, line] = LINE.exec(movement.call) ?? [];

	return line === undefined ? undefined : Number(line);
}

/**
 * Says what moved while nobody touched the phone.
 * @param movements What the phone saw.
 * @param source The addon's main.lua.
 * @param plugin The addon's id.
 * @param guarded The source with each of its timers resting for less motion.
 * @returns The findings about this addon.
 */
export function movementVerdicts(
	movements: Movements,
	source: string,
	plugin: string,
	guarded: Guarded[],
): Verdict[] {
	const remedies: Remedy[] =
		movements.reduced && guarded.length <= MOST_REMEDIES
			? guarded.map(({ line, source: next }) => ({
					label: `Skip the timer on line ${line} for less motion`,
					source: next,
				}))
			: [];

	return movements.found
		.filter((movement) => movement.addon === plugin)
		.map((movement) => ({
			about: `${movement.call} ${movement.ways.join(' ')}`,
			title: sentence(movement, movements.reduced),
			detail: `${movement.steps} steps in ${(movement.lasted_ms / SECOND_MS).toFixed(1)} s, from ${movement.call}`,
			soft: !movements.reduced,
			line: lineOf(movement, source),
			nodes: movement.nodes,
			remedies,
		}));
}

async function run(session: Session): Promise<Judged> {
	const { phone, addonId } = session.control;

	await phone.tool('phone_judge', { command: 'expect_rest' });
	await new Promise((resolve) => setTimeout(resolve, WATCHED_MS));

	const movements = (await phone.tool('phone_judge', {
		command: 'end_rest',
	})) as Movements | null;
	const { source } = session;
	const guarded = (await phone.tool('phone_judge', {
		command: 'resting_timers',
		source,
	})) as Guarded[];

	if (!movements) {
		throw new Error('The phone restarted while it was watched.');
	}

	const verdicts = movementVerdicts(movements, source, addonId, guarded);
	const asked = movements.reduced ? 'with less motion' : 'with full motion';

	return {
		verdicts,
		summary:
			verdicts.length === 0
				? `Nothing of the addon kept moving on this screen ${asked}.`
				: `What kept moving on this screen ${asked}:`,
	};
}

/** Lists what an addon keeps moving on the open screen while nobody touches the phone. */
export const movementCheck: Check = {
	id: 'movement',
	name: 'Movement',
	about: 'Watches the open screen rest for a few seconds. Turn on Reduce Motion under Conditions to see what ignores it. Pictures that play by themselves are left out.',
	busy: 'Watching, do not touch the phone…',
	run,
};
