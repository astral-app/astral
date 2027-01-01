import { type ActivityEntry, type Redraw, runLabel } from '~/studio/activity';

/** Why astral drew its parts again, and how often in the time looked at. */
export type RedrawReason = {
	plugin: string;
	label: string;
	line: string | null;
	times: number;
	parts: number;
	changed: number;
};

const UNKNOWN = 'astral itself';

function reasonOf(entries: ReadonlyMap<number, ActivityEntry>, from: number) {
	const entry = entries.get(from);

	if (entry?.kind === 'call') {
		return {
			label: `astral.${entry.path}`,
			line: entry.line?.replace(`${entry.plugin}:`, 'line ') ?? null,
		};
	}

	return {
		label: entry?.kind === 'run' ? runLabel({ ...entry, times: 1 }) : UNKNOWN,
		line: null,
	};
}

/**
 * The redraws astral did, newest last.
 * @param entries What core recorded.
 * @param since Leaves out redraws before this time, in the recording's milliseconds.
 * @returns The redraws.
 */
export function redraws(entries: ActivityEntry[], since = 0): Redraw[] {
	return entries.filter((entry): entry is Redraw => entry.kind === 'redraw' && entry.at >= since);
}

/**
 * Groups redraws by the call that caused them, the most frequent first. One redraw counts for every call that asked for it.
 * @param entries What core recorded.
 * @param since Leaves out redraws before this time, in the recording's milliseconds.
 * @returns The reasons.
 */
export function redrawReasons(entries: ActivityEntry[], since = 0): RedrawReason[] {
	const byId = new Map(entries.map((entry) => [entry.id, entry]));
	const reasons = new Map<string, RedrawReason>();

	for (const redraw of redraws(entries, since)) {
		const causes = redraw.by.length > 0 ? redraw.by : [{ plugin: '', from: 0 }];

		for (const cause of causes) {
			const { label, line } = reasonOf(byId, cause.from);
			const key = `${cause.plugin} ${label} ${line}`;
			const known = reasons.get(key);
			reasons.set(key, {
				plugin: cause.plugin,
				label,
				line,
				times: (known?.times ?? 0) + 1,
				parts: (known?.parts ?? 0) + redraw.parts,
				changed: (known?.changed ?? 0) + redraw.nodes.length,
			});
		}
	}

	return [...reasons.values()].sort((left, right) => right.times - left.times);
}
