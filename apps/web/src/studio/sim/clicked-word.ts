import type { PhoenixNode } from '~/studio/engine/preview';
import { type ShownWord, wordAround } from '~/studio/word-trail';

type Caret = { node: Node; offset: number };

function caretAt(shown: Document, x: number, y: number): Caret | undefined {
	const position = shown.caretPositionFromPoint?.(x, y);

	if (position) {
		return { node: position.offsetNode, offset: position.offset };
	}

	const range = shown.caretRangeFromPoint?.(x, y);

	return range ? { node: range.startContainer, offset: range.startOffset } : undefined;
}

function textBefore(element: Element, { node, offset }: Caret): string {
	const range = element.ownerDocument.createRange();

	range.setStart(element, 0);
	range.setEnd(node, offset);

	return range.toString();
}

/**
 * Reads the text a node shows.
 * @param element The element that draws it.
 * @param node The node.
 * @returns The text, or undefined when it shows none.
 */
export function textOf(element: Element, node: PhoenixNode): string | undefined {
	const text = node.props.text;

	return (typeof text === 'string' ? text : element.textContent) || undefined;
}

/**
 * Finds the word under the pointer.
 * @param element The element that was clicked.
 * @param text The text its node shows.
 * @param x The point from the left.
 * @param y The point from the top.
 * @returns The word in that text, or undefined where there is none.
 */
export function clickedWord(
	element: Element,
	text: string,
	x: number,
	y: number,
): ShownWord | undefined {
	const caret = caretAt(element.ownerDocument, x, y);

	if (!caret || !element.contains(caret.node)) {
		return undefined;
	}

	const drawn = wordAround(element.textContent ?? '', textBefore(element, caret).length);

	if (!drawn || text.startsWith(drawn.word, drawn.before.length)) {
		return drawn;
	}

	const at = text.indexOf(drawn.word);

	return at < 0 ? undefined : { before: text.slice(0, at), word: drawn.word };
}
