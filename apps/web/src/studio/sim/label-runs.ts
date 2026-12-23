import { createSignal } from 'solid-js';

import type { DrawRun } from '~/studio/engine/preview';

const [packFamily, setPackFamily] = createSignal<string | undefined>(undefined);

export {
	/** The font pack family labels draw in ahead of Discord's, when a font pack is open. */
	packFamily,
	/** Draws labels in a font pack's family, or back in Discord's with undefined. */
	setPackFamily,
};

export type PlacedPiece = { text: string; x: number; width: number; run: DrawRun };

export type PlacedLine = { pieces: PlacedPiece[]; left: number; height: number };

/** A place inside a label, from its corner. */
export type TextPoint = { x: number; y: number };

/**
 * The run of a label under a point.
 * @param lines The label's lines.
 * @param point The point, from the label's corner.
 * @returns The run, or nothing between and beside the words.
 */
export function runAt(lines: PlacedLine[], point: TextPoint): DrawRun | undefined {
	let top = 0;

	for (const line of lines) {
		const x = point.x - line.left;

		if (point.y >= top && point.y < top + line.height) {
			return line.pieces.find((piece) => x >= piece.x && x < piece.x + piece.width)?.run;
		}

		top += line.height;
	}

	return undefined;
}
