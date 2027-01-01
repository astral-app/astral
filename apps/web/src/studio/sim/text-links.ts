import { phoenixLabels, type DrawLabel, type PhoenixNode } from '~/studio/engine/preview';

import { type PlacedLine, runAt, type TextPoint } from './label-runs';
import { wrapRuns } from './text-layout';
import { nodeOf } from './drawn-nodes';
import { wordIn } from './clicked-word';
import type { ShownWord } from '~/studio/word-trail';

const REACH = 4;

type LinkedSpan = { text?: string; link?: string };

export type TextLink = { link: string; text: string };

/** A drawn text, line by line, and a point from its corner. */
export type TouchedText = { label: DrawLabel; lines: PlacedLine[]; point: TextPoint };

/**
 * Whether an element shows text with links a finger can follow.
 * @param element The element.
 * @returns Whether it has any.
 */
export function hasLinks(element: Element): boolean {
	const events = nodeOf(element)?.props.on;

	return Array.isArray(events) && events.includes('linkPress');
}

function placesNear({ x, y }: TextPoint): TextPoint[] {
	return [
		{ x, y },
		{ x: x - REACH, y },
		{ x: x + REACH, y },
		{ x, y: y - REACH },
		{ x, y: y + REACH },
	];
}

function paddingOf(node: PhoenixNode): number[] {
	const { padding } = node.props;

	return Array.isArray(padding) ? padding.map(Number) : [0, 0, 0, 0];
}

/**
 * Lays out the text of an element as the phone drew it.
 * @param element The element.
 * @param point The point on the page.
 * @returns The lines and the point among them, or undefined for an element without text.
 */
export async function touchedText(
	element: Element,
	point: TextPoint,
): Promise<TouchedText | undefined> {
	const node = nodeOf(element);

	if (!node || !(element instanceof HTMLElement)) {
		return undefined;
	}

	const labels = await phoenixLabels({ ...node, children: [] });
	const label = labels[''];

	if (!label) {
		return undefined;
	}

	const bounds = element.getBoundingClientRect();
	const points = element.offsetWidth / bounds.width;
	const [left = 0, top = 0, right = 0] = paddingOf(node);

	return {
		label,
		lines: wrapRuns(label, element.offsetWidth - left - right),
		point: {
			x: (point.x - bounds.left) * points - left,
			y: (point.y - bounds.top) * points - top,
		},
	};
}

/**
 * The link of a text element under a point.
 * @param element The element.
 * @param point The point on the page.
 * @returns The link and the words that carry it, if there is one.
 */
export async function linkAt(element: Element, point: TextPoint): Promise<TextLink | undefined> {
	const touched = hasLinks(element) ? await touchedText(element, point) : undefined;

	if (!touched) {
		return undefined;
	}

	const { label, lines } = touched;
	const spans = (nodeOf(element)?.props.spans ?? []) as LinkedSpan[];

	for (const place of placesNear(touched.point)) {
		const run = runAt(lines, place);
		const span = run && spans[label.runs.indexOf(run)];

		if (span?.link !== undefined) {
			return { link: span.link, text: span.text ?? '' };
		}
	}

	return undefined;
}

/**
 * Finds the word under the pointer.
 * @param element The element that was clicked.
 * @param text The text its node shows.
 * @param point The point on the page.
 * @returns The word in that text, or undefined where there is none.
 */
export async function clickedWord(
	element: Element,
	text: string,
	point: TextPoint,
): Promise<ShownWord | undefined> {
	const touched = await touchedText(element, point).catch(() => undefined);

	return touched && wordIn(text, touched.lines, touched.point);
}
