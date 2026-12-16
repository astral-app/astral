import type { DrawLabel, DrawRun } from '~/playground/engine/preview';

const LABEL_FONT = "'gg sans', 'Noto Sans', sans-serif";
const MONOSPACE_FONT = "'Source Code Pro', ui-monospace, monospace";
const BOLD_WEIGHT = 700;
const LINE_SPACING = 1.25;

/** How much larger than the text an inline emoji is drawn. */
export const EMOJI_SCALE = 1.25;

export type PlacedPiece = { text: string; x: number; width: number; run: DrawRun };

export type PlacedLine = { pieces: PlacedPiece[]; width: number };

const IMAGE_TOKEN = '\uFFFC';

type Measure = (text: string, run: DrawRun) => number;

/**
 * The canvas font a run is drawn in.
 * @param label The label the run belongs to.
 * @param run The run.
 * @returns A CSS font shorthand.
 */
export function runFont(label: DrawLabel, run: DrawRun): string {
	const weight = run.bold ? Math.max(label.weight, BOLD_WEIGHT) : label.weight;

	return `${weight} ${label.size}px ${run.monospace ? MONOSPACE_FONT : LABEL_FONT}`;
}

/**
 * The distance between two baselines of a label.
 * @param label The label.
 * @returns Its line height in points.
 */
export function lineHeightOf(label: DrawLabel): number {
	return label.line_height ?? label.size * LINE_SPACING;
}

function tokens(text: string): string[] {
	return text.split(/(\n|\s+)/).filter(Boolean);
}

function pushPiece(line: PlacedLine, text: string, width: number, run: DrawRun) {
	const last = line.pieces.at(-1);

	if (last && last.run === run) {
		last.text += text;
		last.width += width;
	} else {
		line.pieces.push({ text, x: line.width, width, run });
	}

	line.width += width;
}

function trimEnd(line: PlacedLine, measure: Measure) {
	const last = line.pieces.at(-1);

	if (!last || last.run.image) {
		return;
	}

	const trimmed = last.text.trimEnd();
	const width = measure(trimmed, last.run);
	line.width -= last.width - width;
	last.text = trimmed;
	last.width = width;
}

/**
 * Wraps a label's runs into lines that fit a width, breaking between words.
 * @param label The label.
 * @param width The width to fit.
 * @param measure Measures a piece of text in a run's font.
 * @returns The lines, each piece placed from the line's start.
 */
export function wrapRuns(label: DrawLabel, width: number, measure: Measure): PlacedLine[] {
	const lines: PlacedLine[] = [{ pieces: [], width: 0 }];

	for (const run of label.runs) {
		for (const token of run.image ? [IMAGE_TOKEN] : tokens(run.text)) {
			let line = lines.at(-1)!;

			if (token === '\n') {
				trimEnd(line, measure);
				lines.push({ pieces: [], width: 0 });
				continue;
			}

			const space = /^\s+$/.test(token);

			if (space && line.pieces.length === 0) {
				continue;
			}

			const tokenWidth = run.image ? label.size * EMOJI_SCALE : measure(token, run);

			if (!space && line.width > 0 && line.width + tokenWidth > width + 0.5) {
				trimEnd(line, measure);
				line = { pieces: [], width: 0 };
				lines.push(line);
			}

			pushPiece(line, token, tokenWidth, run);
		}
	}

	trimEnd(lines.at(-1)!, measure);

	return lines;
}

/**
 * Where a line starts inside its box for the label's alignment.
 * @param label The label.
 * @param line The line.
 * @param width The box width.
 * @returns The x offset.
 */
export function lineStart(label: DrawLabel, line: PlacedLine, width: number): number {
	const free = Math.max(0, width - line.width);

	if (label.align === 'center') {
		return free / 2;
	}

	return label.align === 'right' || label.align === 'end' ? free : 0;
}
