import type { PhoenixNode } from '~/studio/engine/preview';
import type { JsonValue } from '~/server/sync';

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

const EMOJI = 'emoji://';
const GLYPH_SIDE = 128;
const GLYPH_SHARE = 0.84;
const RESOURCE = /^res:\/\//;
const PHONE_FILE = 'phone:';

function numberOf(value: JsonValue | undefined): number | undefined {
	return typeof value === 'number' ? value : undefined;
}

function textOf(value: JsonValue | undefined): string | undefined {
	return typeof value === 'string' ? value : undefined;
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
