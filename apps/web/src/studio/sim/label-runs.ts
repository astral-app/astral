import { createSignal } from 'solid-js';

import type { DrawLabel, DrawRun } from '~/studio/engine/preview';

import { screenDirection } from './direction';

/** The fonts Discord's labels are drawn with. */
export const LABEL_FONT = "'gg sans', 'Noto Sans', sans-serif";
const MONOSPACE_FONT = "'Source Code Pro', ui-monospace, monospace";
const LINE_SPACING = 1.25;

const [packFamily, setPackFamily] = createSignal<string | undefined>(undefined);

export {
	/** The font pack family labels draw in ahead of Discord's, when a font pack is open. */
	packFamily,
	/** Draws labels in a font pack's family, or back in Discord's with undefined. */
	setPackFamily,
};

function labelFamily(): string {
	const family = packFamily();

	return family ? `"${family}", ${LABEL_FONT}` : LABEL_FONT;
}

export type PlacedPiece = { text: string; x: number; width: number; run: DrawRun };

export type PlacedLine = { pieces: PlacedPiece[]; start: number; width: number; height: number };

/**
 * The canvas font a run is drawn in.
 * @param label The label the run belongs to.
 * @param run The run.
 * @returns A CSS font shorthand.
 */
export function runFont(label: DrawLabel, run: DrawRun): string {
	const style = run.italic ? 'italic ' : '';
	const family = run.monospace ? MONOSPACE_FONT : labelFamily();

	return `${style}${run.weight ?? label.weight} ${label.size * run.scale}px ${family}`;
}

/**
 * The canvas font a label's plain text is drawn in, which every run shares its baseline with.
 * @param label The label.
 * @returns A CSS font shorthand.
 */
export function labelFont(label: DrawLabel): string {
	return `${label.weight} ${label.size}px ${labelFamily()}`;
}

/**
 * The distance between two baselines of a label.
 * @param label The label.
 * @returns Its line height in points.
 */
export function lineHeightOf(label: DrawLabel): number {
	return label.line_height ?? label.size * LINE_SPACING;
}

/**
 * How far a line moves inside its box for the label's alignment.
 * @param label The label.
 * @param line The line.
 * @param width The box width.
 * @returns The x offset.
 */
export function lineStart(label: DrawLabel, line: PlacedLine, width: number): number {
	const free = Math.max(0, width - line.start - line.width);

	if (label.align === 'center') {
		return free / 2;
	}

	return endsRight(label.align) ? free : 0;
}

function endsRight(align: string | undefined): boolean {
	if (align === 'right' || align === 'left') {
		return align === 'right';
	}

	const rightToLeft = screenDirection() === 'rtl';

	return align === 'end' ? !rightToLeft : rightToLeft;
}

/** A place inside a label, from its corner. */
export type TextPoint = { x: number; y: number };

/**
 * The run of a label under a point.
 * @param lines The label's lines.
 * @param label The label.
 * @param width The width the label is wrapped to.
 * @param point The point, from the label's corner.
 * @returns The run, or nothing between and beside the words.
 */
export function runAt(
	lines: PlacedLine[],
	label: DrawLabel,
	width: number,
	point: TextPoint,
): DrawRun | undefined {
	let top = 0;

	for (const line of lines) {
		const x = point.x - lineStart(label, line, width);

		if (point.y >= top && point.y < top + line.height) {
			return line.pieces.find((piece) => x >= piece.x && x < piece.x + piece.width)?.run;
		}

		top += line.height;
	}

	return undefined;
}
