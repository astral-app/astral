import type { PhoenixNode } from '~/playground/engine/preview';
import type { JsonObject, JsonValue } from '~/server/sync';

import { discordAsset } from '../discord-assets/assets';

import { discordIcon, iconSource } from './icons';
import { phoneFile } from './phone-files';

export type Span = {
	text?: string;
	color?: string;
	bold?: boolean;
	monospace?: boolean;
	background?: string;
	image?: string;
};

type Add = (name: string, value: string | undefined) => void;

const EMOJI = 'emoji://';
const GLYPH_SIDE = 128;
const GLYPH_SHARE = 0.84;
const RESOURCE = /^res:\/\//;
const PHONE_FILE = 'phone:';
const CENTERED = /(^|\|)center/;

const JUSTIFY: Record<string, string> = {
	start: 'flex-start',
	end: 'flex-end',
	center: 'center',
	between: 'space-between',
	'space-between': 'space-between',
	around: 'space-around',
	'space-around': 'space-around',
	evenly: 'space-evenly',
};

const ALIGN: Record<string, string> = {
	start: 'flex-start',
	end: 'flex-end',
	center: 'center',
	stretch: 'stretch',
	baseline: 'baseline',
};

function numberOf(value: JsonValue | undefined): number | undefined {
	return typeof value === 'number' ? value : undefined;
}

function textOf(value: JsonValue | undefined): string | undefined {
	return typeof value === 'string' ? value : undefined;
}

function pixels(value: JsonValue | undefined): string | undefined {
	return typeof value === 'number' ? `${value}px` : undefined;
}

function edges(value: JsonValue | undefined): number[] {
	return Array.isArray(value) && value.length === 4
		? value.map((edge) => Number(edge))
		: [0, 0, 0, 0];
}

function quad(value: JsonValue | undefined): string | undefined {
	if (typeof value === 'number') {
		return `${value}px`;
	}

	if (!Array.isArray(value) || value.length !== 4) {
		return undefined;
	}

	const [left, top, right, bottom] = edges(value);

	return `${top}px ${right}px ${bottom}px ${left}px`;
}

function size(value: JsonValue | undefined): string | undefined {
	return value === 'fill' ? '100%' : pixels(value);
}

/**
 * Whether a node draws text.
 * @param node The node.
 * @returns True for text and inputs.
 */
export function isText(node: PhoenixNode): boolean {
	return node.kind === 'text' || node.kind === 'input';
}

/**
 * Whether a node draws a picture or video.
 * @param node The node.
 * @returns True for images and players.
 */
export function isPicture(node: PhoenixNode): boolean {
	return node.kind === 'image' || node.kind === 'player';
}

function glyphSource(code: string): string {
	const glyph = String.fromCodePoint(
		...code.split('-').map((point) => Number.parseInt(point, 16)),
	);
	const side = GLYPH_SIDE;
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}"><text x="50%" y="50%" dy="0.36em" text-anchor="middle" font-size="${side * GLYPH_SHARE}">${glyph}</text></svg>`;

	return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/**
 * Finds what a picture node shows.
 * @param node The node.
 * @returns A URL, or an empty string when it shows nothing the browser can load.
 */
export function pictureSource(node: PhoenixNode): string {
	const source = textOf(node.props.uri) ?? textOf(node.props.src);

	if (!source) {
		return '';
	}

	if (source.startsWith(PHONE_FILE)) {
		return phoneFile(source.slice(PHONE_FILE.length)) ?? '';
	}

	if (RESOURCE.test(source)) {
		return (
			iconSource(source) ??
			discordIcon(source) ??
			discordAsset(source, node.kind === 'lottie' ? 'lottie' : 'svg') ??
			''
		);
	}

	if (source.startsWith(EMOJI)) {
		return glyphSource(source.slice(EMOJI.length));
	}

	return /^(https?:|data:|blob:|\/)/.test(source) ? source : '';
}

/**
 * Whether an image node is one of Discord's tinted icons, drawn as a mask.
 * @param node The node.
 * @returns True for a tinted `res://` icon or one with no art.
 */
export function isIcon(node: PhoenixNode): boolean {
	const uri = textOf(node.props.uri);

	if (node.kind !== 'image' || !uri || !RESOURCE.test(uri)) {
		return false;
	}

	const source = pictureSource(node);

	return !source || (source.startsWith('/discord-icons/') && typeof node.props.tint === 'string');
}

/**
 * Reads an icon's tint as CSS, with a fully transparent tint kept transparent.
 * @param node The node.
 * @returns The colour, or undefined when it has none.
 */
export function iconTint(node: PhoenixNode): string | undefined {
	const tint = textOf(node.props.tint);

	if (!tint) {
		return undefined;
	}

	return /^#[0-9a-f]{6}00$/i.test(tint) ? 'transparent' : tint;
}

function absolute(props: JsonObject, add: Add) {
	const [left, top, right, bottom] = edges(props.margin);
	const gravity = textOf(props.gravity) ?? 'top|start';
	const fillsWidth = props.width === 'fill';
	const fillsHeight = props.height === 'fill';

	add('position', 'absolute');

	if (fillsWidth || !gravity.includes('end')) {
		add('left', `${left}px`);
	}

	if (fillsWidth || gravity.includes('end')) {
		add('right', `${right}px`);
	}

	if (fillsHeight || !gravity.includes('bottom')) {
		add('top', `${top}px`);
	}

	if (fillsHeight || gravity.includes('bottom')) {
		add('bottom', `${bottom}px`);
	}

	if (!(!fillsWidth && CENTERED.test(gravity) && !gravity.includes('end'))) {
		return;
	}

	add('left', '50%');
	add('translate', '-50% 0');
}

function transform(props: JsonObject): string | undefined {
	const parts: string[] = [];
	const scale = numberOf(props.scaleFactor);
	const rotation = numberOf(props.rotation);

	if (typeof props.translateX === 'number' || typeof props.translateY === 'number') {
		parts.push(
			`translate(${numberOf(props.translateX) ?? 0}px, ${numberOf(props.translateY) ?? 0}px)`,
		);
	}

	if (scale !== undefined && scale !== 1) {
		parts.push(`scale(${scale})`);
	}

	if (rotation !== undefined && rotation !== 0) {
		parts.push(`rotate(${rotation}deg)`);
	}

	return parts.length > 0 ? parts.join(' ') : undefined;
}

function corners(props: JsonObject, add: Add) {
	add('border-top-left-radius', pixels(props.radiusTopLeft));
	add('border-top-right-radius', pixels(props.radiusTopRight));
	add('border-bottom-left-radius', pixels(props.radiusBottomLeft));
	add('border-bottom-right-radius', pixels(props.radiusBottomRight));
}

function border(props: JsonObject, add: Add) {
	const width = numberOf(props.borderWidth);

	if (width === undefined || width <= 0) {
		return;
	}

	const line = `${width}px solid ${textOf(props.borderColor) ?? 'transparent'}`;

	if (!Array.isArray(props.borderSides)) {
		add('border', line);

		return;
	}

	const [top, right, bottom, left] = edges(props.borderSides);

	if (left) {
		add('border-left', line);
	}

	if (top) {
		add('border-top', line);
	}

	if (right) {
		add('border-right', line);
	}

	if (bottom) {
		add('border-bottom', line);
	}
}

function selfAlignment(props: JsonObject, add: Add) {
	const gravity = textOf(props.gravity);

	if (props.absolute === true || !gravity) {
		return;
	}

	add(
		'justify-self',
		gravity.includes('end') ? 'end' : CENTERED.test(gravity) ? 'center' : 'start',
	);
	add(
		'align-self',
		gravity.includes('bottom') ? 'end' : CENTERED.test(gravity) ? 'center' : 'start',
	);
}

function gradientColor(value: JsonValue): string {
	if (typeof value !== 'number') {
		return String(value);
	}

	const [alpha, red, green, blue] = [24, 16, 8, 0].map((shift) => (value >>> shift) & 0xff);

	return `rgb(${red} ${green} ${blue} / ${(alpha ?? 0) / 0xff})`;
}

function gradientOf(props: JsonObject): string | undefined {
	const gradient = props.backgroundGradient;

	if (!gradient || typeof gradient !== 'object') {
		return undefined;
	}

	const details = Array.isArray(gradient) ? { colors: gradient } : gradient;
	const colors = Array.isArray(details.colors) ? details.colors.map(gradientColor) : [];
	const across = props.backgroundGradientAxis === 'horizontal';

	if (colors.length < 2) {
		return undefined;
	}

	return `linear-gradient(${numberOf(details.angle) ?? (across ? 90 : 180)}deg, ${colors.join(', ')})`;
}

function layout(node: PhoenixNode, add: Add) {
	if (node.kind === 'stack' || node.kind === 'navigator') {
		add('display', 'grid');
	} else if (!isText(node)) {
		add('display', 'flex');
		add(
			'flex-direction',
			node.props.direction === 'row' || node.kind === 'hscroll' ? 'row' : 'column',
		);
	}

	if (node.kind === 'list' || node.kind === 'scroll') {
		add('overflow-y', 'auto');
	}

	if (node.kind === 'hscroll') {
		add('overflow-x', 'auto');
	}

	if (node.kind === 'flow') {
		add('flex-wrap', 'wrap');
	}
}

function sizing(props: JsonObject, add: Add) {
	const [left, top, right, bottom] = edges(props.margin);
	const flex = numberOf(props.flex);

	add('justify-content', JUSTIFY[textOf(props.justify) ?? '']);
	add('align-items', ALIGN[textOf(props.align) ?? '']);
	add(
		'flex',
		flex !== undefined && flex > 0
			? `${flex} 1 ${props.flexBasis === 'auto' ? 'auto' : '0'}`
			: undefined,
	);

	if (props.absolute === true && props.width === 'fill') {
		add('width', `calc(100% - ${left + right}px)`);
	} else {
		add('width', size(props.width));
	}

	if (props.absolute === true && props.height === 'fill') {
		add('height', `calc(100% - ${top + bottom}px)`);
	} else {
		add('height', size(props.height));
	}
}

function isAnimatedDimmer(props: JsonObject): boolean {
	return props.worklet !== undefined && props.absolute === true && props.pointerEvents === 'none';
}

function paint(node: PhoenixNode, add: Add) {
	const props = node.props;
	const radius = numberOf(props.radius);

	if (isPicture(node)) {
		add(
			'object-fit',
			props.scale === 'fit' ? 'contain' : props.scale === 'stretch' ? 'fill' : 'cover',
		);
	}

	if (!isAnimatedDimmer(props)) {
		add('background-color', textOf(props.background) ?? textOf(props.bg));
	}

	add('background-image', gradientOf(props));
	add('border-radius', radius === undefined ? undefined : `${Math.min(radius, 9999)}px`);
	corners(props, add);
	border(props, add);
	add('transform', transform(props));
	add('z-index', numberOf(props.zIndex)?.toString());
	add('opacity', numberOf(props.opacity)?.toString());
	add('font-size', pixels(props.fontSize));
	add('font-weight', numberOf(props.fontWeight)?.toString());
	add('color', textOf(props.color));
}

/**
 * Whether core hid a node.
 * @param node The node.
 * @returns True when it draws nothing.
 */
export function isHidden(node: PhoenixNode): boolean {
	return node.props.hidden === true || node.props.display === 'none';
}

function isPageSheet(node: PhoenixNode | undefined): boolean {
	return node?.props.presentation === 'pageSheet';
}

/**
 * The children a node shows: a navigator shows only its current screen.
 * @param node The node.
 * @returns The children to draw.
 */
export function visibleChildren(node: PhoenixNode): PhoenixNode[] {
	if (node.kind !== 'navigator') {
		return node.children;
	}

	const index = numberOf(node.props.index) ?? node.children.length - 1;

	const coversSheet =
		index > 0 && isPageSheet(node.children[index]) && isPageSheet(node.children[index - 1]);

	return node.children.slice(coversSheet ? index - 1 : index, index + 1);
}

function spanImage(image: JsonValue | undefined): string | undefined {
	const uri =
		typeof image === 'string'
			? image
			: image && typeof image === 'object' && !Array.isArray(image)
				? textOf(image.uri)
				: undefined;

	return uri?.startsWith('https://') ? uri : undefined;
}

function spanOf(value: JsonValue): Span {
	if (!value || typeof value !== 'object' || Array.isArray(value)) {
		return {};
	}

	return {
		text: textOf(value.text),
		color: textOf(value.color),
		bold: value.bold === true,
		monospace: value.monospace === true,
		background: textOf(value.background),
		image: spanImage(value.image),
	};
}

/**
 * Splits a text node into styled runs.
 * @param node The node.
 * @returns Its runs, or one run of its plain text.
 */
export function spans(node: PhoenixNode): Span[] {
	if (Array.isArray(node.props.spans)) {
		return node.props.spans.map(spanOf);
	}

	const text = textOf(node.props.text) ?? textOf(node.props.value) ?? '';

	return [{ text, monospace: node.props.fontFamily === 'monospace' }];
}

/**
 * Turns a node's layout and paint props into inline CSS.
 * @param node The node.
 * @returns The CSS declarations.
 */
export function styleOf(node: PhoenixNode): string {
	const props = node.props;
	const rules: string[] = [];
	const maxLines = numberOf(props.maxLines);

	function add(name: string, value: string | undefined) {
		if (value !== undefined) {
			rules.push(`${name}:${value}`);
		}
	}

	layout(node, add);
	add('flex-shrink', props.shrink === true ? '1' : '0');
	selfAlignment(props, add);
	add('position', 'relative');

	if (props.absolute === true) {
		absolute(props, add);
	}

	if (props.clip === true) {
		add('overflow', 'hidden');
	}

	add('min-width', pixels(props.minWidth) ?? '0');
	add('min-height', pixels(props.minHeight) ?? '0');
	add('line-height', pixels(props.lineHeight));
	add('gap', pixels(props.gap));
	add('padding', quad(props.padding));

	if (props.absolute !== true) {
		add('margin', quad(props.margin));
	}

	sizing(props, add);
	paint(node, add);

	if (maxLines !== undefined && maxLines > 0) {
		rules.push(
			'display:-webkit-box',
			'-webkit-box-orient:vertical',
			`-webkit-line-clamp:${maxLines}`,
			'overflow:hidden',
		);
	}

	return rules.join(';');
}

/**
 * Finds a node by the path Yoga's frames name it by.
 * @param tree The root node.
 * @param path The path, empty for the root.
 * @returns The node, if the tree has it.
 */
export function nodeAt(tree: PhoenixNode, path: string): PhoenixNode | undefined {
	if (!path) {
		return tree;
	}

	let node: PhoenixNode | undefined = tree;

	for (const step of path.split('.')) {
		node = node && visibleChildren(node)[Number(step)];
	}

	return node;
}
