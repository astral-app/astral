import type { Happened } from '~/studio/engine/phone';

import { type RenderOp, inputNodes } from './render-ops';

export type BridgeCall = { id: number; method: string; detail: string; reply: string };

export type BridgeChannel = 'invoke' | 'applyOps' | 'platform';

export type BridgeEntry = {
	key: string;
	channel: BridgeChannel;
	at: number;
	title: string;
	detail: string;
	reply: string;
	nodes: number[];
};

const KEPT_ENTRIES = 500;
const SHOWN_OPS = 12;

/**
 * The platform calls fetched since the last one known.
 * @param known The id of the newest call already kept.
 * @param fetched Calls the phone returned.
 * @returns Only the newer calls.
 */
export function newerCalls(known: number, fetched: BridgeCall[]): BridgeCall[] {
	return fetched.filter((call) => call.id > known);
}

/**
 * A request core made to the platform side, as a bridge entry.
 * @param call The call.
 * @param at When the studio saw it.
 * @returns The entry.
 */
export function platformEntry(call: BridgeCall, at: number): BridgeEntry {
	return {
		key: `platform-${call.id}`,
		channel: 'platform',
		at,
		title: call.method,
		detail: call.detail === call.method ? '' : call.detail,
		reply: call.reply,
		nodes: [],
	};
}

/**
 * Something the renderer told the phone, as Phoenix's `invoke` would carry it.
 * @param happened The input.
 * @param sequence A number unique among entries.
 * @param at When it happened.
 * @returns The entry.
 */
export function inputEntry(happened: Happened, sequence: number, at: number): BridgeEntry {
	const { kind, ...rest } = happened;

	return {
		key: `invoke-${sequence}`,
		channel: 'invoke',
		at,
		title: kind,
		detail: JSON.stringify(rest),
		reply: '',
		nodes: inputNodes(happened),
	};
}

function opLine(op: RenderOp): string {
	const props = op.props.length > 0 ? ` ${op.props.join(', ')}` : '';

	return `${op.op} #${op.node} ${op.label}${props}`;
}

function opsSummary(ops: RenderOp[]): string {
	const counts = ['create', 'update', 'remove'].map(
		(name) => [name, ops.filter((op) => op.op === name).length] as const,
	);

	return counts
		.filter(([, count]) => count > 0)
		.map(([name, count]) => `${count} ${name}`)
		.join(', ');
}

/**
 * One frame's changes from the phone to the renderer, as Phoenix's `applyOps` would carry them.
 * @param ops The frame's operations.
 * @param sequence A number unique among entries.
 * @param at When the frame arrived.
 * @returns The entry.
 */
export function opsEntry(ops: RenderOp[], sequence: number, at: number): BridgeEntry {
	const shown = ops.slice(0, SHOWN_OPS).map(opLine);
	const more = ops.length > SHOWN_OPS ? [`and ${ops.length - SHOWN_OPS} more`] : [];

	return {
		key: `ops-${sequence}`,
		channel: 'applyOps',
		at,
		title: opsSummary(ops),
		detail: [...shown, ...more].join('\n'),
		reply: '',
		nodes: ops.map((op) => op.node),
	};
}

/**
 * Adds entries to the ones kept, oldest first, keeping the newest.
 * @param kept The entries so far.
 * @param added New entries.
 * @returns The entries to keep.
 */
export function keepEntries(kept: BridgeEntry[], added: BridgeEntry[]): BridgeEntry[] {
	return [...kept, ...added].toSorted((a, b) => a.at - b.at).slice(-KEPT_ENTRIES);
}

function nodeFilter(wanted: string): number | undefined {
	const match = /^#(\d+)$/.exec(wanted);

	return match ? Number(match[1]) : undefined;
}

/**
 * The entries a filter keeps: `#12` keeps those touching node 12, other text matches channel, title or detail.
 * @param entries The entries.
 * @param filter What to look for; empty keeps every entry.
 * @param channels The channels shown.
 * @returns The matching entries.
 */
export function matchingEntries(
	entries: BridgeEntry[],
	filter: string,
	channels: ReadonlySet<BridgeChannel>,
): BridgeEntry[] {
	const wanted = filter.trim().toLowerCase();
	const node = nodeFilter(wanted);
	const shown = entries.filter((entry) => channels.has(entry.channel));

	if (node !== undefined) {
		return shown.filter((entry) => entry.nodes.includes(node));
	}

	return wanted
		? shown.filter((entry) =>
				`${entry.channel} ${entry.title} ${entry.detail}`.toLowerCase().includes(wanted),
			)
		: shown;
}
