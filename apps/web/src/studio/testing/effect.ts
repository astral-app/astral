import type { SimulatedPhone } from '~/studio/engine/phone';
import type { JsonObject } from '~/json';
import type * as rust from '~/studio/engine/rust/phone-hunt-effect.gen';
import { pause } from '~/studio/judge/spare-phone';

import type { Attempt } from './hunt';

/** One difference between a phone with the addon and one without it. */
export type Contrast = rust.Contrast;

/** Steps after which the addon shows what it does. */
export type Effect = rust.Effect;

export type Shown = rust.Shown;

type Tools = Pick<SimulatedPhone, 'tool'>;

const NOTHING = 'nothing';
const WITHOUT_TEXT = ' without a text';
const WORDS: (string | null)[] = [null, 'text', 'accessibilityLabel', 'spans'];
const BETWEEN_STEPS_MS = 1200;
const LAST_ANSWER_MS = 600;
const BATCH_MS = 250;
const LONGEST_MS = 60_000;

function quoted(words: string): string {
	return words.endsWith(WITHOUT_TEXT) ? 'Something without a text' : `“${words}”`;
}

function describeScreen(contrast: Extract<Contrast, { kind: 'screen' }>): string {
	const { element, property, without, with: shown } = contrast;

	if (!WORDS.includes(property)) {
		return `The ${property} of ${element || 'a part of the screen'} is ${shown} instead of ${without}`;
	}

	if (without === NOTHING) {
		return `${quoted(shown)} appears`;
	}

	if (shown === NOTHING) {
		return `${quoted(without)} is gone`;
	}

	return without === shown
		? `${quoted(shown)} looks different`
		: `${quoted(shown)} instead of ${quoted(without)}`;
}

function kinds(effects: string[]): string {
	const names = effects.map((effect) => String((JSON.parse(effect) as JsonObject).kind));

	return [...new Set(names)].join(', ');
}

function describeOnlyOne(without: string, shown: string): string {
	return [
		shown && `Only with the addon: ${shown}`,
		without && `Only without the addon: ${without}`,
	]
		.filter(Boolean)
		.join('. ');
}

/**
 * Says how the phone with the addon differs.
 * @param contrast The difference.
 * @returns A short sentence.
 */
export function describeContrast(contrast: Contrast): string {
	switch (contrast.kind) {
		case 'screen':
			return describeScreen(contrast);
		case 'felt':
			return describeOnlyOne(kinds(contrast.without), kinds(contrast.with));
		case 'sent':
			return describeOnlyOne(contrast.without.join(', '), contrast.with.join(', '));
	}
}

/**
 * Looks for steps that show what the addon does, for at most a minute.
 * @param phone A phone nobody is using, with the addon on it.
 * @param plugin The addon's id.
 * @param seed Chooses what is tried.
 * @param report Receives the state after every batch and answers whether to go on.
 * @returns What was found.
 */
export async function findEffect(
	phone: Tools,
	plugin: string,
	seed: number,
	report: (shown: Shown) => boolean,
): Promise<Shown> {
	const ends = performance.now() + LONGEST_MS;
	let shown = (await phone.tool('phone_judge', {
		command: 'try',
		addon: plugin,
		trial: { kind: 'effect', seed },
	})) as Shown;
	let steps = 1;

	while (report(shown) && !shown.done && performance.now() < ends) {
		const begun = performance.now();

		shown = (await phone.tool('phone_judge', { command: 'go_on', steps })) as Shown;

		const each = (performance.now() - begun) / steps;

		steps = Math.max(1, Math.min(steps * 2, Math.floor(BATCH_MS / each)));
	}

	return shown;
}

/**
 * Does the steps of an effect one after another, slowly enough to watch.
 * @param phone The phone someone is looking at.
 * @param plugin The addon's id.
 * @param effect The effect.
 * @param begins Told the place of each step as it begins, and answers whether to go on.
 * @returns The nodes on the screen the effect is about.
 */
export async function playEffect(
	phone: Tools,
	plugin: string,
	{ attempt, contrasts, place }: Effect,
	begins: (step: number) => boolean,
): Promise<number[]> {
	const here = (await phone.tool('phone_hunt', {
		command: 'prepare',
		plugin,
		attempt,
		place,
	})) as Attempt;

	try {
		for (const [step, deed] of here.deeds.entries()) {
			await pause(BETWEEN_STEPS_MS);

			if (!begins(step)) {
				return [];
			}

			await phone.tool('phone_hunt', { command: 'act', plugin, deed });
		}

		await pause(LAST_ANSWER_MS);
	} finally {
		await phone.tool('phone_hunt', { command: 'finish' });
	}

	return (await phone.tool('phone_hunt', { command: 'outline', plugin, contrasts })) as number[];
}
