import { phoenixLabels, type PhoenixNode } from '~/playground/engine/preview';

import { runAt, runFont, wrapRuns, type TextPoint } from './label-runs';
import { nodeOf } from './phoenix-inspector';

const REACH = 4;

type LinkedSpan = { text?: string; link?: string };

export type TextLink = { link: string; text: string };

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
 * The link of a text element under a point.
 * @param element The element.
 * @param point The point on the page.
 * @returns The link and the words that carry it, if there is one.
 */
export async function linkAt(element: Element, point: TextPoint): Promise<TextLink | undefined> {
	const node = nodeOf(element);

	if (!node || !hasLinks(element) || !(element instanceof HTMLElement)) {
		return undefined;
	}

	const labels = await phoenixLabels({ ...node, children: [] });
	const label = labels[''];
	const context = new OffscreenCanvas(1, 1).getContext('2d');

	if (!label || !context) {
		return undefined;
	}

	const bounds = element.getBoundingClientRect();
	const points = element.offsetWidth / bounds.width;
	const [left = 0, top = 0, right = 0] = paddingOf(node);
	const width = element.offsetWidth - left - right;
	const lines = wrapRuns(label, width, (text, run) => {
		context.font = runFont(label, run);

		return context.measureText(text).width;
	});
	const touched = {
		x: (point.x - bounds.left) * points - left,
		y: (point.y - bounds.top) * points - top,
	};
	const spans = (node.props.spans ?? []) as LinkedSpan[];

	for (const place of placesNear(touched)) {
		const run = runAt(lines, label, width, place);
		const span = run && spans[label.runs.indexOf(run)];

		if (span?.link !== undefined) {
			return { link: span.link, text: span.text ?? '' };
		}
	}

	return undefined;
}
