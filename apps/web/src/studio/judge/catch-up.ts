import type { CatchUp, Taller } from '~/studio/engine/rust/phone-judge-catch-up.gen';
import type { Session } from '~/studio/session';

import { lineOfByte } from './source-place';
import { onSparePhone, pause } from './spare-phone';
import type { Check, Judged, Verdict } from './verdict';

const DELIVERED_MS = 1500;
const LINE = /:(\d+)$/;

function swipes(count: number): string {
	return `${count} ${count === 1 ? 'swipe' : 'swipes'}`;
}

function points(taller: Taller): string {
	const rounded = Math.round(taller.points);

	return `${rounded} ${rounded === 1 ? 'point' : 'points'}`;
}

/**
 * Says what an addon adds to the way through the unread messages.
 * @param caught The chat measured with the addon and without it.
 * @param source The addon's main.lua.
 * @param plugin The addon's id.
 * @returns A finding for each place in the code that makes messages taller, if that costs a swipe.
 */
export function catchUpVerdicts(caught: CatchUp, source: string, plugin: string): Verdict[] {
	if (caught.swipes <= caught.swipes_before) {
		return [];
	}

	return caught.taller
		.filter((taller) => taller.addon === plugin)
		.map((taller) => {
			const [, line] = LINE.exec(taller.call) ?? [];
			const which =
				taller.messages === caught.messages
					? 'each message'
					: `${taller.messages} of ${caught.messages} messages`;

			return {
				about: taller.call,
				title: `Catching up: ${swipes(caught.swipes)} instead of ${caught.swipes_before}, because this adds ${points(taller)} to ${which}`,
				detail: `One screen shows ${caught.shown.toFixed(1)} messages instead of ${caught.shown_before.toFixed(1)}. Drag its height in Arrange and the count follows.`,
				soft: caught.swipes - caught.swipes_before <= 1,
				line:
					taller.offset === null
						? line === undefined
							? undefined
							: Number(line)
						: lineOfByte(source, taller.offset),
			};
		});
}

async function run(session: Session): Promise<Judged> {
	const { control } = session;
	const caught = await onSparePhone(control, async (phone) => {
		await phone.tool('phone_judge', { command: 'fall_behind' });
		await pause(DELIVERED_MS);

		return (await phone.tool('phone_judge', { command: 'catch_up' })) as CatchUp | null;
	});

	if (!caught) {
		throw new Error('The phone has no chat open.');
	}

	const { source } = session;
	const makers = caught.taller.filter((taller) => taller.addon === control.addonId);
	const verdicts = await Promise.all(
		catchUpVerdicts(caught, source, control.addonId).map(async (verdict, index) => {
			const offset = makers[index]?.offset ?? null;
			const nodes =
				offset === null
					? []
					: ((await control.phone.tool('phone_judge', {
							command: 'made_at',
							addon: control.addonId,
							offset,
						})) as number[]);

			return { ...verdict, nodes };
		}),
	);

	return {
		verdicts,
		summary: `${caught.messages} unread messages take ${swipes(caught.swipes)}, and ${swipes(caught.swipes_before)} without the addon.`,
	};
}

/** Counts how many more swipes it takes to read the unread messages with the addon. */
export const catchUpCheck: Check = {
	id: 'catch-up',
	name: 'Catching up',
	about: 'Lays the same 100 unread messages out with the addon and without it and counts the swipes to read them. One swipe moves four fifths of the chat.',
	busy: 'Measuring the chat…',
	follows: true,
	run,
};
