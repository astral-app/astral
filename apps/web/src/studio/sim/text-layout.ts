import type { DrawLabel, DrawRun, MeasuredText } from '~/studio/engine/preview';
import { engine } from '~/studio/engine/engine';

import type { PlacedLine } from './label-runs';

type WrappedPiece = { text: string; x: number; width: number; run: number; ending: boolean };

type WrappedLine = { pieces: WrappedPiece[]; start: number; width: number; height: number };

/**
 * Measures a label for Yoga with the phone's fonts, shaped and broken into words in Rust.
 * @param label The label.
 * @returns The width of every word and gap, and the label's line height and first indent.
 */
export function measuredText(label: DrawLabel): MeasuredText {
	return engine.tool<MeasuredText>('text_measure', JSON.stringify(label));
}

/**
 * Wraps a label's runs into lines that fit a width, as the phone does: Unicode line breaks, gg sans advances and an ellipsis at the line limit.
 * @param label The label.
 * @param width The width to fit.
 * @returns The lines, each piece placed from the label's left edge.
 */
export function wrapRuns(label: DrawLabel, width: number): PlacedLine[] {
	const lines = engine.tool<WrappedLine[]>('text_wrap', JSON.stringify({ label, width }));
	const endings = new Map<number, DrawRun>();

	function runOf({ run, ending }: WrappedPiece): DrawRun {
		const source = label.runs[run]!;

		if (!ending) {
			return source;
		}

		const shortened = endings.get(run) ?? {
			...source,
			emoji: null,
			image: null,
			advance: null,
		};

		endings.set(run, shortened);

		return shortened;
	}

	return lines.map(({ pieces, start, width: used, height }) => ({
		start,
		width: used,
		height,
		pieces: pieces.map((piece) => ({
			text: piece.text,
			x: piece.x,
			width: piece.width,
			run: runOf(piece),
		})),
	}));
}
