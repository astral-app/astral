import type { JsonObject, JsonValue } from '~/server/sync';

import type { ActivityEntry } from './activity';
import type { PhoneFrame } from './engine/phone';
import { callText, runLabel } from './activity';

export type MomentCause = { kind: string } & { [name: string]: JsonValue };

/** Something that happened on the phone and the screen it led to. */
export type Moment = {
	id: number;
	at: number | null;
	cause: MomentCause;
	told: JsonObject[];
	activity: number;
	route: string | null;
	changed: number;
};

export type NodeChange = {
	kind: 'added' | 'changed' | 'removed';
	node: number;
	label: string;
	props?: Record<string, [JsonValue, JsonValue]>;
};

/** A screen of the past and how it differs from the one before. */
export type PastScreen = { frame: PhoneFrame; changes: NodeChange[]; count: number };

export type WrittenScenario = { text: string; missed: string[] };

const CLOCK = new Intl.DateTimeFormat('en-GB', { timeStyle: 'medium' });
const VALUE_LENGTH = 60;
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

function toldText(told: JsonObject): string {
	const text = ['line', 'name', 'title', 'url', 'text', 'host', 'path'].find(
		(name) => typeof told[name] === 'string',
	);

	return text ? `${told.kind}: ${told[text]}` : String(told.kind);
}

function entryLine(entry: ActivityEntry): string {
	switch (entry.kind) {
		case 'call':
			return callText(entry);
		case 'gateway':
			return `${entry.type} ${entry.outcome}`;
		case 'log':
			return entry.text;
		case 'run':
			return entry.error ? `${runLabel(entry)} failed: ${entry.error}` : runLabel(entry);
	}
}

/**
 * Lists what the addon and the phone did during a moment.
 * @param moment The moment.
 * @param next The moment after it, when there is one.
 * @param entries What core recorded of the addon.
 * @returns One line per thing done.
 */
export function momentLines(
	moment: Moment,
	next: Moment | undefined,
	entries: ActivityEntry[],
): { kind: string; text: string }[] {
	const until = next?.activity ?? Number.POSITIVE_INFINITY;

	return [
		...entries
			.filter((entry) => entry.id > moment.activity && entry.id <= until)
			.map((entry) => ({ kind: entry.kind, text: entryLine(entry) })),
		...moment.told
			.filter((told) => told.kind !== 'log' && told.kind !== 'load')
			.map((told) => ({ kind: 'phone', text: toldText(told) })),
	];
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
