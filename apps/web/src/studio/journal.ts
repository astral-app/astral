import type { JsonObject, JsonValue } from '~/json';

import type { PhoneFrame } from './engine/phone';
import type { Chain, Step } from './engine/rust/phone-chain.gen';
import type * as rust from './engine/rust/phone-journal.gen';
import type { Refreshed } from './engine/rust/phone-refreshed.gen';
import type { Written } from './engine/rust/phone-scenario.gen';

export type MomentCause = { kind: string } & { [name: string]: JsonValue };

/** Something that happened on the phone and the screen it led to. */
export type Moment = Omit<rust.Listed, 'cause' | 'told'> & {
	cause: MomentCause;
	told: JsonObject[];
};

export type NodeChange = rust.NodeChange;

/** A screen of the past and how it differs from the one before. */
export type PastScreen = Omit<rust.Look, 'frame'> & { frame: PhoneFrame };

export type WrittenScenario = Written;

export type { Chain };

const CLOCK = new Intl.DateTimeFormat('en-GB', { timeStyle: 'medium' });
const VALUE_LENGTH = 60;
const SHORTEST_BAR = 0.5;
const TITLES: Record<string, (text: (name: string) => string) => string> = {
	start: () => 'Phone started',
	tap: (text) => `Tapped ${text('label')}`,
	hold: (text) => `Held ${text('label')}`,
	type: (text) => `Typed “${text('text')}” into ${text('label')}`,
	slide: (text) => `Moved ${text('label')} to ${text('value')}`,
	open: (text) => `Opened ${text('route')}`,
	back: () => 'Went back',
	reply: () => 'Swiped to reply',
	submit: () => 'Pressed Return',
	dismiss: () => 'Closed a sheet',
	gateway: (text) => `Discord sent ${text('event')}`,
	person: (text) => `${text('name')}: ${text('deed')}`,
	addon: () => 'Loaded the addon',
	condition: (text) => `Switched ${text('name')}`,
	phone: () => 'Changed on its own',
};

/**
 * Says what started a moment.
 * @param cause The moment's cause.
 * @returns A short title.
 */
export function causeText(cause: MomentCause): string {
	return TITLES[cause.kind]?.((name) => String(cause[name] ?? '')) ?? cause.kind;
}

/**
 * Writes a moment's time of day.
 * @param moment The moment.
 * @returns The time, or an empty string while it is not known.
 */
export function momentTime(moment: Moment): string {
	return moment.at === null ? '' : CLOCK.format(moment.at);
}

/**
 * Places a step's bar between the chain's first and last step.
 * @param steps The chain's steps.
 * @param step The step.
 * @returns Where it starts and how long it is, in percent, or nothing when its time is not known.
 */
export function stepBar(steps: Step[], step: Step): { left: string; width: string } | undefined {
	const end = (one: Step) => (one.at_ms ?? 0) + one.took_ms;
	const whole = Math.max(...steps.map(end), 1);

	return step.at_ms === null
		? undefined
		: {
				left: `${(step.at_ms / whole) * 100}%`,
				width: `${Math.max((step.took_ms / whole) * 100, SHORTEST_BAR)}%`,
			};
}

/**
 * Writes when a step began and how long it took.
 * @param step The step.
 * @returns Its times, or an empty string when they are not known.
 */
export function stepTime(step: Step): string {
	if (step.at_ms === null) {
		return '';
	}

	const took = step.took_ms >= 1 ? ` for ${Math.round(step.took_ms)} ms` : '';

	return `+${Math.round(step.at_ms)} ms${took}`;
}

/**
 * Says what a full refresh changed and which smaller one would have done.
 * @param refreshed What the refresh asked and changed.
 * @returns The sentence and the call to use instead, when there is one.
 */
export function refreshAdvice(refreshed: Refreshed): { text: string; call: string | null } {
	const { asked, changed, named, smaller } = refreshed;
	const names = changed > 0 ? `: ${named.join(', ')}` : '';
	const text = `A full refresh asked ${asked} parts of the screen again and ${changed} changed${names}.`;

	return smaller
		? {
				text: `${text} This one would ask ${smaller.asked}:`,
				call: `astral.ui.refresh({ ${smaller.kind} = ${JSON.stringify(smaller.value)} })`,
			}
		: { text, call: null };
}

/**
 * Shortens a property's value to one line.
 * @param value The value.
 * @returns Its text.
 */
export function shortValue(value: JsonValue): string {
	const text = value === null ? 'nothing' : JSON.stringify(value);

	return text.length > VALUE_LENGTH ? `${text.slice(0, VALUE_LENGTH)}…` : text;
}

/**
 * Adds newly listed moments to the known ones, replacing the ones that grew.
 * @param known The known moments.
 * @param listed The moments just read, oldest first.
 * @returns The moments so far.
 */
export function joinMoments(known: Moment[], listed: Moment[]): Moment[] {
	const first = listed[0]?.id;

	return first === undefined
		? known
		: [...known.filter((moment) => moment.id < first), ...listed];
}
