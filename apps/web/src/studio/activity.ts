import type { JsonObject, JsonValue } from '~/json';
import type { AuditedUi } from './engine/preview';

type Recorded = { id: number; run: number; plugin: string; at: number };

/** A part of an addon core ran: its main file, a timer, an event handler or a press. */
export type Run = Recorded & {
	kind: 'run';
	stage: string;
	times: number;
	ms: number;
	instructions: number;
	error?: string;
};

export type ApiCall = Recorded & {
	kind: 'call';
	path: string;
	arguments: JsonValue[];
	line?: string | null;
};
export type LoggedLine = Recorded & { kind: 'log'; text: string };
export type Dispatch = Recorded & { kind: 'gateway'; type: string; outcome: string };
/** One time astral worked its parts of the screen out again. Discord's own redraws are not among them. */
export type Redraw = Recorded & {
	kind: 'redraw';
	from: number;
	parts: number;
	whole: boolean;
	nodes: number[];
	asked: number;
	by: { plugin: string; from: number }[];
};
export type ActivityEntry = Run | ApiCall | LoggedLine | Dispatch | Redraw;

export type WaitingTimer = { id: number; plugin: string; interval: number; delay: number };
export type Subscription = { plugin: string; event: string; types: string[]; handlers: number };

/** What core recorded of the addon: what ran, and what waits to run. */
export type Activity = {
	revision: number;
	entries: ActivityEntry[];
	timers: WaitingTimer[];
	events: Subscription[];
};

export type TimelineEntry = { id: number; kind: ActivityEntry['kind'] | 'error'; text: string };

export type TimelineStep = { run: Run; entries: TimelineEntry[] };

export const NO_ACTIVITY: Activity = { revision: 0, entries: [], timers: [], events: [] };

const SHORT_TOASTS = new Set(['success', 'info', 'warning', 'error']);
const THOUSAND = 1000;

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Sums what each stage of one addon cost in the phone.
 * @param entries The recorded activity.
 * @param plugin The addon's id.
 * @returns Runs, total and worst milliseconds per stage.
 */
export function stageCosts(
	entries: readonly ActivityEntry[],
	plugin: string,
): { stage: string; runs: number; total_ms: number; worst_ms: number }[] {
	const costs = new Map<
		string,
		{ stage: string; runs: number; total_ms: number; worst_ms: number }
	>();

	for (const entry of entries) {
		if (entry.kind !== 'run' || entry.plugin !== plugin) {
			continue;
		}

		const cost = costs.get(entry.stage) ?? {
			stage: entry.stage,
			runs: 0,
			total_ms: 0,
			worst_ms: 0,
		};
		cost.runs += entry.times;
		cost.total_ms += entry.ms;
		cost.worst_ms = Math.max(cost.worst_ms, entry.ms / Math.max(entry.times, 1));
		costs.set(entry.stage, cost);
	}

	return [...costs.values()];
}

/**
 * Writes an API call the way an addon does.
 * @param call The recorded call.
 * @returns Its path and arguments.
 */
export function callText(call: ApiCall): string {
	return `${call.path}(${call.arguments.map((argument) => JSON.stringify(argument)).join(', ')})`;
}

function entryText(entry: ActivityEntry): string {
	switch (entry.kind) {
		case 'run':
			return runLabel(entry);
		case 'call':
			return callText(entry);
		case 'log':
			return entry.text;
		case 'gateway':
			return `${entry.type} ${entry.outcome}`;
		case 'redraw':
			return `astral drew ${entry.parts} parts again, ${entry.nodes.length} changed`;
	}
}

/**
 * Names a run by the part of the addon it entered and how often it repeated.
 * @param run The run.
 * @returns The label.
 */
export function runLabel(run: Run): string {
	const stage = run.stage.replaceAll('_', ' ');

	return run.times > 1 ? `${stage} ×${run.times}` : stage;
}

/**
 * Groups what an addon did by the run that did it, oldest first.
 * @param entries The recorded entries.
 * @returns One step per outermost run.
 */
export function timeline(entries: ActivityEntry[]): TimelineStep[] {
	const steps = new Map<number, TimelineStep>();
	const outermost = new Map<number, number>();

	for (const entry of entries) {
		const top = outermost.get(entry.run) ?? entry.run;
		const step = steps.get(top);

		if (entry.kind === 'run') {
			outermost.set(entry.id, step ? top : entry.id);
		}

		if (entry.kind === 'run' && !step) {
			steps.set(entry.id, { run: entry, entries: [] });
		} else {
			step?.entries.push({ id: entry.id, kind: entry.kind, text: entryText(entry) });
		}

		if (entry.kind === 'run' && entry.error) {
			steps
				.get(outermost.get(entry.id) ?? entry.id)
				?.entries.push({ id: -entry.id, kind: 'error', text: entry.error });
		}
	}

	return [...steps.values()];
}

/**
 * Describes what a run cost.
 * @param run The run.
 * @returns Its time, and its approximate instruction count when it ran enough to count.
 */
export function costText(run: Run): string {
	const time = `${run.ms.toFixed(2)} ms`;

	if (run.instructions === 0) {
		return time;
	}

	const instructions =
		run.instructions >= THOUSAND
			? `${(run.instructions / THOUSAND).toFixed(1)}k`
			: String(run.instructions);

	return `${time} · ~${instructions} instructions`;
}

function toastSpec(path: string, [first, second]: JsonValue[]): JsonValue | undefined {
	if (path === 'ui.toast') {
		return { title: first ?? '', content: second ?? '' };
	}

	const tone = path.startsWith('toasts.') ? path.slice('toasts.'.length) : '';

	if (tone === 'show') {
		return first;
	}

	return SHORT_TOASTS.has(tone)
		? { ...(isObject(second) ? second : {}), title: first ?? '', tone }
		: undefined;
}

/**
 * Finds the sheets and toasts an addon opened.
 * @param entries The recorded entries.
 * @returns Each spec once.
 */
export function openedUi(entries: ActivityEntry[]): AuditedUi[] {
	const opened = new Map<string, AuditedUi>();

	for (const entry of entries) {
		if (entry.kind !== 'call') {
			continue;
		}

		const kind = entry.path === 'ui.sheet' ? 'sheet' : 'toast';
		const spec = kind === 'sheet' ? entry.arguments[0] : toastSpec(entry.path, entry.arguments);

		if (isObject(spec)) {
			opened.set(JSON.stringify([kind, spec]), { kind, spec });
		}
	}

	return [...opened.values()];
}
