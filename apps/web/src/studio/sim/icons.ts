import { createSignal } from 'solid-js';

import logo from '../../../../../packages/assets/logo.svg';
import code from '../../../../../packages/assets/code.svg';
import simpleLogo from '../../../../../packages/assets/logo-simple.svg';
import people from '../../../../../packages/assets/people.svg';
import plug from '../../../../../packages/assets/plug.svg';

import packUrl from '../../../../../target/studio/discord-icons.pack?url';
import { DISCORD_ICONS } from './discord-icons';

const [overrides, setOverrides] = createSignal(new Map<string, string>());
const [restyled, setRestyled] = createSignal(new Map<string, string>());
const [generated, setGenerated] = createSignal(new Map<string, string>());
const ASTRAL_ART = new Map([
	['astral_logo', logo],
	['astral_logo-simple', simpleLogo],
	['astral_code', code],
	['astral_people', people],
	['astral_plug', plug],
]);
const ICON_SIZES = [24, 20, 18, 16, 14, 12];
const PACK_MAGIC = 'AIP1';
const DEFAULT_AVATAR = /^https:\/\/cdn\.discordapp\.com\/embed\/avatars\/(\d)\.png/;
const [packed, setPacked] = createSignal(new Map<string, Blob>());
const packedUrls = new Map<string, string>();
const packedSources = new Set<string>();

// Liquid Glass redraws each of Discord's icons, so its shapes stand in as masks for any the app's own art lacks.
const stockFiles = import.meta.glob<string>(
	'../../../../../packages/addons/icon-packs/liquid-glass/icons/*@3x.png',
	{ query: '?url', import: 'default', eager: true },
);
const stock = new Map(
	Object.entries(stockFiles).map(([path, url]) => [
		path.slice(path.lastIndexOf('/') + 1).replace(/@3x\.png$/, ''),
		url,
	]),
);

/** An icon name, `res://` path or file name, as its bare name. */
function bareName(value: string): string {
	return value
		.replace(/^res:\/\//, '')
		.replace(/#\d+$/, '')
		.replace(/(@\dx)?\.png$/, '');
}

function readPack(bytes: ArrayBuffer): Map<string, Blob> {
	const view = new DataView(bytes);
	const decoder = new TextDecoder();
	const magic = decoder.decode(new Uint8Array(bytes, 0, PACK_MAGIC.length));
	const icons = new Map<string, Blob>();

	if (magic !== PACK_MAGIC) {
		throw new Error(`${packUrl} is not an icon pack`);
	}

	const count = view.getUint32(4, true);
	const entries: [string, number][] = [];
	let at = 8;

	for (let index = 0; index < count; index += 1) {
		const nameLength = view.getUint16(at, true);
		const name = decoder.decode(new Uint8Array(bytes, at + 2, nameLength));

		entries.push([name, view.getUint32(at + 2 + nameLength, true)]);
		at += 6 + nameLength;
	}

	for (const [name, length] of entries) {
		icons.set(name, new Blob([bytes.slice(at, at + length)], { type: 'image/png' }));
		at += length;
	}

	return icons;
}

async function loadPack() {
	try {
		const response = await fetch(packUrl);

		if (!response.ok) {
			throw new Error(`${response.status} ${response.statusText}`);
		}

		setPacked(readPack(await response.arrayBuffer()));
	} catch (error) {
		console.warn(`Failed to load the Discord icon pack ${packUrl}:`, error);
	}
}

if (typeof window !== 'undefined') {
	void loadPack();
}

function packedUrl(name: string): string | undefined {
	const blob = packed().get(name);

	if (!blob) {
		return undefined;
	}

	const known = packedUrls.get(name);

	if (known) {
		return known;
	}

	const url = URL.createObjectURL(blob);

	packedUrls.set(name, url);
	packedSources.add(url);

	return url;
}

function discordFile(name: string): string | undefined {
	return DISCORD_ICONS.has(name) ? (packedUrl(name) ?? `/discord-icons/${name}.png`) : undefined;
}

/**
 * Whether an image URL is one of Discord's own icons, from the icon pack or its folder.
 * @param source The image URL.
 * @returns True for Discord's icon art.
 */
export function isDiscordArt(source: string): boolean {
	return source.startsWith('/discord-icons/') || packedSources.has(source);
}

export function defaultAvatar(source: string): string | undefined {
	const shade = DEFAULT_AVATAR.exec(source)?.[1];

	return shade && `/default-avatars/${shade}.png`;
}

function sizedFile(name: string): string | undefined {
	const stem = name
		.replace(/^ic_mana_/, '')
		.split('_')
		.map((word) => word.charAt(0).toUpperCase() + word.slice(1))
		.join('');
	const size = ICON_SIZES.find((candidate) => DISCORD_ICONS.has(`${stem}Icon_${candidate}px`));

	return size === undefined ? undefined : discordFile(`${stem}Icon_${size}px`);
}

/**
 * Finds the art the app ships for an icon: Discord's, taken from the Android app, or astral's.
 * @param value An icon name or `res://` path.
 * @returns The image URL, or undefined when the app ships no such icon.
 */
export function discordIcon(value: string): string | undefined {
	const name = bareName(value);
	const own = ASTRAL_ART.get(name);

	if (own) {
		return own;
	}

	const plain = name.replace(/^rn_/, '').replace(/__\w+$/, '');

	return discordFile(name) ?? discordFile(plain) ?? sizedFile(plain);
}

/**
 * Replaces the icon pack's images that the phone draws in place of Discord's icons.
 * @param next Image URLs keyed by icon name.
 */
export function setIconOverrides(next: Map<string, string>) {
	setOverrides(next);
}

/**
 * Replaces the images made by the icon pack's recipe, which stand behind the ones it brings itself.
 * @param next Image URLs keyed by icon name.
 */
export function setRestyledIcons(next: Map<string, string>) {
	setRestyled(next);
}

/**
 * Finds the image to draw for an icon: a direct URL, or the icon pack's replacement.
 * @param value An icon name, `res://` path or URL.
 * @returns The image URL, or undefined to draw the stock shape.
 */
export function iconSource(value: string): string | undefined {
	if (/^(https?|blob):/.test(value)) {
		return value;
	}

	const name = bareName(value);

	return generated().get(name) ?? overrides().get(name) ?? restyled().get(name);
}

/**
 * Keeps an image an addon made with `astral.images.from_png`, so `res://` URIs naming it draw.
 * @param name The image's name, without `res://`.
 * @param url An object URL for its PNG.
 */
export function addGeneratedImage(name: string, url: string) {
	setGenerated((known) => new Map(known).set(name, url));
}

/**
 * The stand-in shape for one of Discord's icons, drawn as a mask in the icon's tint.
 * @param value An icon name or `res://` path.
 * @returns The mask image's URL, or undefined for an unknown icon.
 */
export function stockIcon(value: string): string | undefined {
	return discordIcon(value) ?? stock.get(bareName(value));
}
