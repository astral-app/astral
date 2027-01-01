import type { SimulatedPhone } from '~/studio/engine/phone';
import type * as rust from '~/studio/engine/rust/phone-hunt.gen';
import type * as studio from '~/studio/engine/rust/studio-phone.gen';
import type * as web from '~/studio/engine/rust/phone-web.gen';
import type { JsonObject } from '~/json';

/** What a hunt starts with: attempts that earlier hunts learned, tried first, and tests with rules to break. */
export type Brought = { known?: Attempt[]; tests?: studio.TestFile[] };

/** One thing the bug finder did to the addon. */
export type Deed = rust.Deed;

/** Things done in order, and where the addon's random numbers start. */
export type Attempt = rust.Attempt;

export type Crash = rust.Crash;

export type HuntedTest = studio.HuntedTest;

export type MissedWay = rust.MissedWay;

export type HuntReport = rust.Report;

type Tools = Pick<SimulatedPhone, 'tool'>;

const BATCH_MS = 250;
const MOST_AT_ONCE = 200;
const SETTINGS_BUTTON = 'astral.row.button.';
const VOICE_STATE = 4;

/**
 * Tries things on an addon until told to stop.
 * @param phone A phone nobody is using, with the addon on it.
 * @param plugin The addon's id.
 * @param seed Chooses what is tried; the same seed tries the same things.
 * @param report Receives the state of the hunt after every batch and answers whether to go on.
 * @param brought What it starts with.
 */
export async function hunt(
	phone: Tools,
	plugin: string,
	seed: number,
	report: (report: HuntReport) => boolean | Promise<boolean>,
	{ known = [], tests = [] }: Brought = {},
) {
	let goOn = await report(
		(await phone.tool('phone_hunt', {
			command: 'begin',
			plugin,
			seed,
			known,
			tests,
		})) as HuntReport,
	);

	let trials = 1;

	while (goOn) {
		const begun = performance.now();
		const found = (await phone.tool('phone_hunt', {
			command: 'step',
			trials,
		})) as HuntReport;
		const each = (performance.now() - begun) / trials;

		trials = Math.max(1, Math.min(MOST_AT_ONCE, trials * 2, Math.floor(BATCH_MS / each)));
		goOn = await report(found);
	}
}

function eventDetail(event: JsonObject): string {
	const data = event.d as JsonObject | undefined;
	const content = data?.content;

	return typeof content === 'string' ? ` with ${JSON.stringify(content)}` : '';
}

function controlName(label: string): string {
	if (label.startsWith(SETTINGS_BUTTON)) {
		return `the button ${label.slice(SETTINGS_BUTTON.length)} in its settings`;
	}

	return label || 'an unnamed control';
}

function describeAnswer({ status, body }: web.WebAnswer): string {
	if (status === 0) {
		return 'nothing, as if it cannot be reached';
	}

	const text = typeof body === 'string' ? body : JSON.stringify(body);

	return `${status} with ${text === '' ? 'an empty text' : text}`;
}

/**
 * Whether a step needs an answer that the bug finder made up.
 * @param attempt The attempt.
 * @returns Whether it has one.
 */
export function hasMadeUpAnswer(attempt: Attempt): boolean {
	return attempt.deeds.some((deed) => deed.kind === 'answer');
}

/**
 * Says what a step does.
 * @param deed The step.
 * @returns A short sentence.
 */
export function describeDeed(deed: Deed): string {
	switch (deed.kind) {
		case 'gateway':
			return `Discord sends ${String((deed.event as JsonObject).t)}${eventDetail(deed.event as JsonObject)}`;
		case 'say':
			return `Send ${JSON.stringify(deed.text)}`;
		case 'setting':
			return `Set ${deed.key} to ${JSON.stringify(deed.value)}`;
		case 'timer':
			return `Timer ${deed.nth + 1} fires`;
		case 'system':
			return `The phone reports ${deed.event}`;
		case 'link':
			return `Open the link ${deed.url}`;
		case 'sent':
			return deed.op === VOICE_STATE
				? 'Join, call or leave a voice channel'
				: `Discord sends op ${deed.op}`;
		case 'shown':
			return `Discord shows ${deed.id}`;
		case 'open':
			return deed.route === 'addon.settings'
				? "Open the addon's settings"
				: `Open ${deed.route}`;
		case 'press':
			return `${deed.hold ? 'Hold' : 'Tap'} ${controlName(deed.label)}`;
		case 'type':
			return `Type ${JSON.stringify(deed.text)} into ${deed.label || 'an unnamed field'}`;
		case 'answer':
			return `${deed.url} answers ${describeAnswer(deed)}`;
		case 'restart':
			return 'The addon restarts';
		case 'unstored':
			return 'Discord draws messages it has not stored';
	}
}

/**
 * Says what an attempt does, step by step.
 * @param attempt The attempt.
 * @returns A short sentence for each step.
 */
export function describeAttempt(attempt: Attempt): string[] {
	const start = attempt.seed === 0 ? [] : [`Random numbers start from ${attempt.seed}`];

	return [...start, ...attempt.deeds.map(describeDeed)];
}
