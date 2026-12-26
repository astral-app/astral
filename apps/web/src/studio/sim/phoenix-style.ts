import type { PhoenixNode } from '~/studio/engine/preview';
import type { JsonValue } from '~/json';

import { discordAsset } from '../discord-assets/assets';

import { discordIcon, iconSource, isDiscordArt } from './icons';
import { phoneFile } from './phone-files';
import { sampleFile } from './sample-files';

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

	return /^(https?:|picked:|data:|blob:|\/)/.test(source) ? (sampleFile(source) ?? source) : '';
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

	return !source || (isDiscordArt(source) && typeof node.props.tint === 'string');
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
 * @param node A node of the shown tree.
 * @returns True when it draws nothing.
 */
export function isHidden(node: PhoenixNode): boolean {
	return node.props.hidden === true;
}

/**
 * A text node's styled runs, as the shown tree carries them.
 * @param node A text node of the shown tree.
 * @returns Its runs.
 */
export function spans(node: PhoenixNode): Span[] {
	return Array.isArray(node.props.shownSpans) ? (node.props.shownSpans as Span[]) : [];
}

/**
 * Finds a node by the path Yoga's frames name it by.
 * @param tree The root of the shown tree.
 * @param path The path, empty for the root.
 * @returns The node, if the tree has it.
 */
export function nodeAt(tree: PhoenixNode, path: string): PhoenixNode | undefined {
	if (!path) {
		return tree;
	}

	let node: PhoenixNode | undefined = tree;

	for (const step of path.split('.')) {
		node = node?.children[Number(step)];
	}

	return node;
}
