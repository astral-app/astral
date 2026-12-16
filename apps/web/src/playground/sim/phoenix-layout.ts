import type {
	MeasuredText,
	PhoenixFrame,
	PhoenixFrames,
	PhoenixNode,
} from '~/playground/engine/preview';

import { EMOJI_SCALE } from './label-runs';
import { isHidden, isText, spans, styleOf, visibleChildren } from './phoenix-style';

const MEASURE_STYLE =
	'position:absolute;visibility:hidden;white-space:pre;width:auto;height:auto;min-height:0;max-height:none;min-width:0;max-width:none;padding:0;margin:0;border:0;display:inline-block;-webkit-line-clamp:none;left:0;top:0';
const LINE_SAMPLE = 'Ag';
const DEFAULT_FONT_SIZE = 16;
const IMAGE_STAND_IN = ' ';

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

function textOfNode(node: PhoenixNode): string {
	return spans(node)
		.map((span) => (span.image ? IMAGE_STAND_IN : (span.text ?? '')))
		.join('');
}

function measureOne(probe: HTMLSpanElement, node: PhoenixNode, scale: number): MeasuredText {
	probe.setAttribute('style', `${styleOf(node)};${MEASURE_STYLE}`);
	probe.textContent = LINE_SAMPLE;
	const line = probe.getBoundingClientRect().height / scale;
	const size = typeof node.props.fontSize === 'number' ? node.props.fontSize : DEFAULT_FONT_SIZE;
	const widths = textOfNode(node)
		.split('\n')
		.map((text) => {
			probe.textContent = text;

			const images = text.split(IMAGE_STAND_IN).length - 1;

			return probe.getBoundingClientRect().width / scale + images * size * (EMOJI_SCALE - 1);
		});

	return { widths, line };
}

function collect(node: PhoenixNode, path: string, found: [string, PhoenixNode][]) {
	if (isHidden(node)) {
		return;
	}

	if (isText(node)) {
		found.push([path, node]);

		return;
	}

	for (const [index, child] of visibleChildren(node).entries()) {
		collect(child, childPath(path, index), found);
	}
}

/**
 * Measures every text node of a tree with the page's fonts, for Yoga to wrap.
 * @param host An element inside the phone, so the probe inherits its fonts.
 * @param tree The node tree.
 * @returns Each text node's line widths and line height, by path.
 */
export function measureTexts(host: HTMLElement, tree: PhoenixNode): Record<string, MeasuredText> {
	const found: [string, PhoenixNode][] = [];

	collect(tree, '', found);
	const probe = document.createElement('span');
	const scale = host.offsetWidth > 0 ? host.getBoundingClientRect().width / host.offsetWidth : 1;

	host.append(probe);
	const texts = Object.fromEntries(
		found.map(([path, node]) => [path, measureOne(probe, node, scale || 1)]),
	);

	probe.remove();

	return texts;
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
