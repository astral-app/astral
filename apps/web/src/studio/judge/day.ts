import type { Interruption, Way } from '~/studio/engine/rust/phone-judge-day.gen';
import type { Session } from '~/studio/session';

import { lineOfCall } from './source-place';
import { tryOut } from './trials';
import type { Check, Judged, Verdict } from './verdict';

const MINUTE_MS = 60_000;
const PART_MS = 10 * MINUTE_MS;
const PARTS = 24 * 6;
/** More than this in ten minutes is a flood. */
export const MOST_IN_A_PART = 10;
const AWAKE_PARTS = 17 * 6;
const SEED = 7;

const WAYS: Record<Way, [string, string]> = {
	toast: ['toast', 'toasts'],
	buzz: ['buzz', 'buzzes'],
	sound: ['sound', 'sounds'],
	notification: ['notification', 'notifications'],
	spoken: ['announcement', 'announcements'],
};

type Flood = { from: number; found: Interruption[] };

function clock(part: number): string {
	const minutes = part * 10;

	return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
}

function counted(count: number, way: Way): string {
	return `${count} ${WAYS[way][count === 1 ? 0 : 1]}`;
}

function commonest<T>(items: T[]): { item: T; count: number } | undefined {
	const counts = new Map<T, number>();

	for (const item of items) {
		counts.set(item, (counts.get(item) ?? 0) + 1);
	}

	const [first] = [...counts].toSorted(([, one], [, other]) => other - one);

	return first && { item: first[0], count: first[1] };
}

/**
 * Counts the interruptions of every ten minutes.
 * @param interruptions The interruptions of one day.
 * @returns One number for each ten minutes, from midnight.
 */
export function dayParts(interruptions: Interruption[]): number[] {
	const parts = Array.from({ length: PARTS }, () => 0);

	for (const { at_ms } of interruptions) {
		parts[Math.min(PARTS - 1, Math.floor(at_ms / PART_MS))]! += 1;
	}

	return parts;
}

/**
 * Leaves out what the same line says about the same person too soon again.
 * @param interruptions The interruptions of one day, in order.
 * @param minutes How long one person stays quiet.
 * @returns What is left.
 */
export function spacedOut(interruptions: Interruption[], minutes: number): Interruption[] {
	const last = new Map<string, number>();

	return interruptions.filter(({ at_ms, line, person }) => {
		const key = `${line} ${person}`;
		const before = last.get(key);

		if (person !== null && before !== undefined && at_ms - before < minutes * MINUTE_MS) {
			return false;
		}

		last.set(key, at_ms);

		return true;
	});
}

/**
 * Finds the line that interrupts most.
 * @param interruptions The interruptions of one day.
 * @returns The line, from 1, or undefined when none is known.
 */
export function busiestLine(interruptions: Interruption[]): number | undefined {
	const line = commonest(interruptions.map((one) => one.line))?.item;

	return line ? lineOfCall(line) : undefined;
}

function floodsIn(interruptions: Interruption[]): Flood[] {
	const floods: Flood[] = [];

	for (const [part, count] of dayParts(interruptions).entries()) {
		if (count > MOST_IN_A_PART) {
			floods.push({
				from: part,
				found: interruptions.filter(({ at_ms }) => Math.floor(at_ms / PART_MS) === part),
			});
		}
	}

	return floods;
}

/**
 * Says when an addon asks for attention too often.
 * @param interruptions The interruptions of one day.
 * @returns A finding for the worst flood, or a softer one for a day that is noisy all along.
 */
export function dayVerdicts(interruptions: Interruption[]): Verdict[] {
	const floods = floodsIn(interruptions);
	const [worst] = floods.toSorted((one, other) => other.found.length - one.found.length);

	if (!worst) {
		const each = interruptions.length / AWAKE_PARTS;

		return each <= 1
			? []
			: [
					{
						about: 'average',
						title: `Interrupts ${each.toFixed(1)} times every ten minutes, all day`,
						detail: 'Control rooms aim for about one alarm in ten minutes.',
						soft: true,
					},
				];
	}

	const way = commonest(worst.found.map((one) => one.way))!;
	const line = commonest(worst.found.map((one) => one.line))!;
	const person = commonest(worst.found.map((one) => one.person))!;
	const number = line.item === null ? undefined : lineOfCall(line.item);
	const from =
		number === undefined
			? ''
			: `, ${line.count === worst.found.length ? 'all' : line.count} from line ${number}`;
	const about = person.item === null ? '' : `, ${person.count} about ${person.item}`;

	return [
		{
			about: 'flood',
			title: `Flood at ${clock(worst.from)}: ${counted(way.count, way.item)}${from}${about}`,
			detail: `More than ten in ten minutes is more than people can follow. ${floods.length === 1 ? 'It happened once' : `It happened ${floods.length} times`} on this day.`,
			line: number,
		},
	];
}

async function run(session: Session): Promise<Judged> {
	const { interruptions, messages } = await tryOut(session, { kind: 'day', seed: SEED });

	return {
		verdicts: dayVerdicts(interruptions),
		summary: `${interruptions.length} interruptions on an invented day with ${messages} messages. The numbers compare settings and versions; they do not predict a real day.`,
		day: interruptions,
	};
}

/** Lives through a day and counts how often the addon asks for attention. */
export const dayCheck: Check = {
	id: 'day',
	name: 'A whole day',
	about: 'Lives through a day of the simulated Discord at full speed, with a quiet night and a busy evening, and counts every toast, buzz, sound, notification and announcement.',
	busy: 'Living through a day…',
	run,
};
