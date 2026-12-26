import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixFrames, PhoenixNode } from '~/studio/engine/preview';

import { childPath } from './phoenix-layout';
import { nodeAt } from './phoenix-style';

type Screen = { tree: PhoenixNode; frames: PhoenixFrames };

function rowsOf({ tree, frames }: Screen, scroller: string) {
	const rows = (nodeAt(tree, scroller)?.children ?? []) as ScreenNode[];

	return rows.flatMap((row, index) => {
		const frame = frames[childPath(scroller, index)];

		return frame ? [{ id: row.id, top: frame[1], bottom: frame[1] + frame[3] }] : [];
	});
}

/**
 * How far a list's rows moved when it was drawn again, so the row at its top edge can stay where it is while rows
 * above it come and go.
 * @param before The screen as it was drawn.
 * @param after The screen that replaces it.
 * @param scroller The path of the list.
 * @param offset How far the list was scrolled down.
 * @returns The distance, or 0 when that row is gone.
 */
export function rowsMovedBy(
	before: Screen,
	after: Screen,
	scroller: string,
	offset: number,
): number {
	const held = rowsOf(before, scroller).find((row) => row.bottom > offset);
	const now = held && rowsOf(after, scroller).find((row) => row.id === held.id);

	return held && now ? now.top - held.top : 0;
}
