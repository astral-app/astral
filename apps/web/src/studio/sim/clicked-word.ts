import type { PhoenixNode } from '~/studio/engine/preview';
import { type ShownWord, wordAround, wordsOf } from '~/studio/word-trail';

import type { PlacedLine, TextPoint } from './label-runs';

type Span = { text?: string };

/**
 * Reads the text a node shows.
 * @param node The node.
 * @returns The text, or undefined when it shows none.
 */
export function textOf({ props }: PhoenixNode): string | undefined {
	const spans = Array.isArray(props.spans) ? (props.spans as Span[]) : [];
	const text =
		typeof props.text === 'string' ? props.text : spans.map((span) => span.text ?? '').join('');

	return text || undefined;
}

/**
 * Finds the word at a point of a drawn text.
 * @param text The text.
 * @param lines The lines it was drawn in.
 * @param point The point, from the text's corner.
 * @returns The word, or undefined between and beside the words.
 */
export function wordIn(text: string, lines: PlacedLine[], point: TextPoint): ShownWord | undefined {
	let top = 0;
	let passed = 0;

	for (const { pieces, left, height } of lines) {
		const isLine = point.y >= top && point.y < top + height;

		for (const piece of pieces) {
			const along = (point.x - left - piece.x) / piece.width;

			if (isLine && along >= 0 && along < 1) {
				const touched = wordAround(piece.text, Math.floor(along * piece.text.length));

				return touched && nearest(text, touched.word, passed + touched.before.length);
			}

			passed += piece.text.length;
		}

		top += height;
	}

	return undefined;
}

function nearest(text: string, wanted: string, at: number): ShownWord | undefined {
	return wordsOf(text)
		.filter(({ word }) => word === wanted)
		.toSorted(
			(one, other) => Math.abs(one.before.length - at) - Math.abs(other.before.length - at),
		)[0];
}
