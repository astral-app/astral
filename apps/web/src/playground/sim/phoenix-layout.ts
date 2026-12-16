import {
	phoenixLabels,
	type DrawLabel,
	type MeasuredText,
	type PhoenixFrame,
	type PhoenixFrames,
	type PhoenixNode,
} from '~/playground/engine/preview';

import { measuredText, runFont } from './label-runs';
import { visibleChildren } from './phoenix-style';

const GUESSED_WIDTH = 0.5;

/**
 * The path of a child, as Yoga's frames name it.
 * @param parent The parent's path.
 * @param index The child's index among the visible children.
 * @returns The child's path.
 */
export function childPath(parent: string, index: number): string {
	return parent === '' ? `${index}` : `${parent}.${index}`;
}

/**
 * Inline CSS that places a node on its Yoga frame.
 * @param frame The frame, relative to the parent.
 * @returns The CSS declarations, empty without a frame.
 */
export function frameStyle(frame: PhoenixFrame | undefined): string {
	if (!frame) {
		return '';
	}

	const [x, y, width, height] = frame;

	return `;position:absolute;box-sizing:border-box;left:${x}px;top:${y}px;width:${width}px !important;height:${height}px !important;max-height:none;right:auto;bottom:auto;margin:0;translate:none;flex:none;grid-area:auto`;
}

let ruler: OffscreenCanvasRenderingContext2D | null | undefined;

function measureLabel(label: DrawLabel): MeasuredText {
	ruler ??= new OffscreenCanvas(1, 1).getContext('2d');

	return measuredText(label, (text, run) => {
		if (!ruler) {
			return text.length * label.size * run.scale * GUESSED_WIDTH;
		}

		ruler.font = runFont(label, run);

		return ruler.measureText(text).width;
	});
}

/**
 * Measures every text node of a tree with the fonts it is drawn in, for Yoga to wrap.
 * @param tree The node tree.
 * @returns Each text node's measured pieces, by path.
 */
export async function measureTexts(tree: PhoenixNode): Promise<Record<string, MeasuredText>> {
	const labels = await phoenixLabels(tree);

	return Object.fromEntries(
		Object.entries(labels).map(([path, label]) => [path, measureLabel(label)]),
	);
}

function paddingEnd(node: PhoenixNode): [right: number, bottom: number] {
	const padding = node.props.padding;

	if (typeof padding === 'number') {
		return [padding, padding];
	}

	return Array.isArray(padding) && padding.length === 4
		? [Number(padding[2]) || 0, Number(padding[3]) || 0]
		: [0, 0];
}

/**
 * Where a laid-out scroll container's content ends, end padding included. Browsers leave a
 * scroller's end padding out of its scrollable area when every child is absolutely placed.
 * @param node The node.
 * @param path Its path.
 * @param frames The tree's frames.
 * @returns The end corner, or undefined for a node that does not scroll or is not laid out.
 */
export function scrollEnd(
	node: PhoenixNode,
	path: string,
	frames: PhoenixFrames | undefined,
): [x: number, y: number] | undefined {
	if (!frames || !['list', 'scroll', 'hscroll'].includes(node.kind)) {
		return undefined;
	}

	const [right, bottom] = paddingEnd(node);
	let x = 0;
	let y = 0;

	for (const index of visibleChildren(node).keys()) {
		const frame = frames[childPath(path, index)];

		if (frame) {
			x = Math.max(x, frame[0] + frame[2]);
			y = Math.max(y, frame[1] + frame[3]);
		}
	}

	return [x + right, y + bottom];
}
