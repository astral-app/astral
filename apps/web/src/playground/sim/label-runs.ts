import type { DrawLabel, DrawRun } from '~/playground/engine/preview';

/** The fonts Discord's labels are drawn with. */
export const LABEL_FONT = "'gg sans', 'Noto Sans', sans-serif";
const MONOSPACE_FONT = "'Source Code Pro', ui-monospace, monospace";
const BOLD_WEIGHT = 700;
const LINE_SPACING = 1.25;

/** How much larger than the text an inline emoji is drawn. */
export const EMOJI_SCALE = 1.25;

export type PlacedPiece = { text: string; x: number; width: number; run: DrawRun };

export type PlacedLine = { pieces: PlacedPiece[]; width: number };

const IMAGE_TOKEN = '\uFFFC';
const ELLIPSIS = '…';
const FIT_SLACK = 0.5;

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

function fittingPart(text: string, width: number, run: DrawRun, measure: Measure): string {
	const characters = [...text];
	let low = 0;
	let high = characters.length;

	while (low < high) {
		const middle = Math.ceil((low + high) / 2);

		if (measure(characters.slice(0, middle).join(''), run) <= width + FIT_SLACK) {
			low = middle;
		} else {
			high = middle - 1;
		}
	}

	return characters.slice(0, low).join('');
}

function shortened(pieces: PlacedPiece[], width: number, measure: Measure): PlacedLine {
	const cut: PlacedLine = { pieces: [], width: 0 };

	for (const { text, width: pieceWidth, run } of pieces) {
		const room = width - cut.width - measure(ELLIPSIS, run);

		if (pieceWidth <= room) {
			pushPiece(cut, text, pieceWidth, run);
			continue;
		}

		const part = run.image ? '' : fittingPart(text, room - FIT_SLACK, run, measure).trimEnd();
		const ending = { ...run, image: null };

		pushPiece(cut, `${part}${ELLIPSIS}`, measure(`${part}${ELLIPSIS}`, ending), ending);

		return cut;
	}

	return cut;
}

/**
 * Wraps a label's runs into lines that fit a width, breaking between words, or inside one wider than a line.
 * A label with a line limit ends in an ellipsis where its text is cut off.
 * @param label The label.
 * @param width The width to fit.
 * @param measure Measures a piece of text in a run's font.
 * @returns The lines, each piece placed from the line's start.
 */
export function wrapRuns(label: DrawLabel, width: number, measure: Measure): PlacedLine[] {
	const lines: PlacedLine[] = [{ pieces: [], width: 0 }];
	const midWord = new Set<PlacedLine>();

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

			if (!space && line.width > 0 && line.width + tokenWidth > width + FIT_SLACK) {
				trimEnd(line, measure);
				line = { pieces: [], width: 0 };
				lines.push(line);
			}

			let rest = token;
			let restWidth = tokenWidth;

			while (!run.image && !space && restWidth > width + FIT_SLACK) {
				const part = fittingPart(rest, width, run, measure);

				if (!part) {
					break;
				}

				pushPiece(line, part, measure(part, run), run);
				line = { pieces: [], width: 0 };
				lines.push(line);
				midWord.add(line);
				rest = rest.slice(part.length);
				restWidth = measure(rest, run);
			}

			pushPiece(line, rest, restWidth, run);
		}
	}

	trimEnd(lines.at(-1)!, measure);

	const limit = label.max_lines ?? lines.length;
	const last = lines[limit - 1];
	const cut = lines[limit];

	if (!last || !cut) {
		return lines;
	}

	const run = cut.pieces[0]?.run ?? last.pieces.at(-1)?.run;
	const gap =
		run && !midWord.has(cut) ? [{ text: ' ', x: 0, width: measure(' ', run), run }] : [];
	const ending = shortened([...last.pieces, ...gap, ...cut.pieces], width, measure);

	return [...lines.slice(0, limit - 1), ending];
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
