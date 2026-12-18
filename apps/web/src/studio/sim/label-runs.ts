import type { DrawLabel, DrawRun, MeasuredText } from '~/studio/engine/preview';
import { screenDirection } from './direction';

/** The fonts Discord's labels are drawn with. */
export const LABEL_FONT = "'gg sans', 'Noto Sans', sans-serif";
const MONOSPACE_FONT = "'Source Code Pro', ui-monospace, monospace";
const LINE_SPACING = 1.25;
const EMOJI_SCALE = 1.25;
const ELLIPSIS = '…';
const FIT_SLACK = 0.5;
const INSIDE_WORD = /(?<=[/?])(?=[\p{L}\p{N}])|(?<=\p{L}-)(?=\p{L})/u;

export type PlacedPiece = { text: string; x: number; width: number; run: DrawRun };

export type PlacedLine = { pieces: PlacedPiece[]; start: number; width: number; height: number };

type Part = { text: string; width: number; run: DrawRun; opens?: boolean };

type Token = {
	kind: 'word' | 'space' | 'break';
	parts: Part[];
	width: number;
	height: number;
};

type Measure = (text: string, run: DrawRun) => number;

/**
 * The canvas font a run is drawn in.
 * @param label The label the run belongs to.
 * @param run The run.
 * @returns A CSS font shorthand.
 */
export function runFont(label: DrawLabel, run: DrawRun): string {
	const style = run.italic ? 'italic ' : '';
	const family = run.monospace ? MONOSPACE_FONT : LABEL_FONT;

	return `${style}${run.weight ?? label.weight} ${label.size * run.scale}px ${family}`;
}

/**
 * The canvas font a label's plain text is drawn in, which every run shares its baseline with.
 * @param label The label.
 * @returns A CSS font shorthand.
 */
export function labelFont(label: DrawLabel): string {
	return `${label.weight} ${label.size}px ${LABEL_FONT}`;
}

/**
 * The distance between two baselines of a label.
 * @param label The label.
 * @returns Its line height in points.
 */
export function lineHeightOf(label: DrawLabel): number {
	return label.line_height ?? label.size * LINE_SPACING;
}

function kindOf(text: string): Token['kind'] {
	if (text === '\n') {
		return 'break';
	}

	return /^\s+$/.test(text) ? 'space' : 'word';
}

function partsOf(label: DrawLabel, run: DrawRun, measure: Measure): Part[] {
	if (run.emoji) {
		return [{ text: run.image ? '' : run.text, width: run.emoji.width, run, opens: true }];
	}

	if (run.image) {
		return [{ text: '', width: run.image.size ?? label.size * EMOJI_SCALE, run }];
	}

	if (run.advance !== null) {
		return [{ text: '', width: run.advance, run }];
	}

	return run.text
		.split(/(\n|[^\S\n]+)/)
		.filter(Boolean)
		.flatMap((text) =>
			text.split(INSIDE_WORD).map((part, index) => ({
				text: part,
				width: kindOf(part) === 'break' ? 0 : measure(part, run),
				run,
				opens: index > 0,
			})),
		);
}

function tokensOf(label: DrawLabel, measure: Measure): Token[] {
	const tokens: Token[] = [];

	for (const part of label.runs.flatMap((run) => partsOf(label, run, measure))) {
		const { emoji, image } = part.run;
		const kind = part.text && !emoji ? kindOf(part.text) : 'word';
		const height = emoji?.size ?? (image ? part.width : 0);
		const last = tokens.at(-1);

		const joined =
			kind === 'word' &&
			last?.kind === 'word' &&
			!part.opens &&
			!last.parts.at(-1)!.run.emoji;

		if (joined) {
			last.parts.push(part);
			last.width += part.width;
			last.height = Math.max(last.height, height);
		} else {
			tokens.push({ kind, parts: [part], width: part.width, height });
		}
	}

	return tokens;
}

/**
 * Measures a label for Yoga, which wraps it as it is drawn.
 * @param label The label.
 * @param measure Measures a piece of text in a run's font.
 * @returns The width of every word and gap, and the label's line height and first indent.
 */
export function measuredText(label: DrawLabel, measure: Measure): MeasuredText {
	return {
		pieces: tokensOf(label, measure).map(({ kind, width, height }) => [kind, width, height]),
		line: lineHeightOf(label),
		indent: label.indent,
	};
}

function pushPiece(line: PlacedLine, { text, width, run }: Part) {
	const last = line.pieces.at(-1);

	if (last && last.run === run && text) {
		last.text += text;
		last.width += width;
	} else {
		line.pieces.push({ text, x: line.start + line.width, width, run });
	}

	line.width += width;
}

function trimEnd(line: PlacedLine, measure: Measure) {
	const last = line.pieces.at(-1);

	if (!last?.text || last.run.emoji) {
		return;
	}

	const trimmed = last.text.trimEnd();
	const width = measure(trimmed, last.run);
	line.width -= last.width - width;
	last.text = trimmed;
	last.width = width;

	if (!trimmed) {
		line.pieces.pop();
	}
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

function shortened(
	{ start, height }: PlacedLine,
	pieces: PlacedPiece[],
	width: number,
	measure: Measure,
): PlacedLine {
	const cut: PlacedLine = { pieces: [], start, width: 0, height };

	for (const { text, width: pieceWidth, run } of pieces) {
		const room = width - start - cut.width - measure(ELLIPSIS, run);

		if (pieceWidth <= room) {
			pushPiece(cut, { text, width: pieceWidth, run });
			continue;
		}

		const part =
			!run.emoji && text && fittingPart(text, room - FIT_SLACK, run, measure).trimEnd();
		const ending = { ...run, emoji: null, image: null, advance: null };
		const shown = `${part || ''}${ELLIPSIS}`;

		pushPiece(cut, { text: shown, width: measure(shown, ending), run: ending });

		return cut;
	}

	return cut;
}

/**
 * Wraps a label's runs into lines that fit a width, breaking between words, or inside one wider than a line.
 * A line grows with the pictures in it. A label with a line limit ends in an ellipsis where its text is cut off.
 * @param label The label.
 * @param width The width to fit.
 * @param measure Measures a piece of text in a run's font.
 * @returns The lines, each piece placed from the label's left edge.
 */
export function wrapRuns(label: DrawLabel, width: number, measure: Measure): PlacedLine[] {
	const height = lineHeightOf(label);
	const emptyLine = (start = 0): PlacedLine => ({ pieces: [], start, width: 0, height });
	const lines = [emptyLine(label.indent)];
	const midWord = new Set<PlacedLine>();
	const room = (line: PlacedLine) => width - line.start - line.width;

	function addLine(): PlacedLine {
		const line = emptyLine();

		lines.push(line);

		return line;
	}

	function addLongPart(part: Part) {
		let line = lines.at(-1)!;
		let rest = part;

		while (rest.text && !rest.run.emoji && rest.width > room(line) + FIT_SLACK) {
			const text = fittingPart(rest.text, room(line), rest.run, measure);

			if (!text && line.width === 0) {
				break;
			}

			if (text) {
				pushPiece(line, { ...rest, text, width: measure(text, rest.run) });
			}

			line = addLine();
			midWord.add(line);

			const left = rest.text.slice(text.length);
			rest = { ...rest, text: left, width: measure(left, rest.run) };
		}

		pushPiece(line, rest);
	}

	for (const token of tokensOf(label, measure)) {
		let line = lines.at(-1)!;

		if (token.kind === 'break') {
			trimEnd(line, measure);
			addLine();
			continue;
		}

		if (token.kind === 'space') {
			if (line.width > 0 || lines.length === 1) {
				token.parts.forEach((part) => pushPiece(line, part));
			}

			continue;
		}

		if (line.start + line.width > 0 && token.width > room(line) + FIT_SLACK) {
			trimEnd(line, measure);
			line = addLine();
		}

		line.height = Math.max(line.height, token.height);
		token.parts.forEach(addLongPart);
	}

	if (lines.length > 1) {
		trimEnd(lines.at(-1)!, measure);
	}

	const limit = label.max_lines ?? lines.length;
	const last = lines[limit - 1];
	const cut = lines[limit];

	if (!last || !cut) {
		return lines;
	}

	const run = cut.pieces[0]?.run ?? last.pieces.at(-1)?.run;
	const gap =
		run && !midWord.has(cut) ? [{ text: ' ', x: 0, width: measure(' ', run), run }] : [];
	const ending = shortened(last, [...last.pieces, ...gap, ...cut.pieces], width, measure);

	return [...lines.slice(0, limit - 1), ending];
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
