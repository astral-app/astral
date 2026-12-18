import { createSignal } from 'solid-js';

import logo from '../../../../../packages/assets/logo.svg';
import code from '../../../../../packages/assets/code.svg';
import simpleLogo from '../../../../../packages/assets/logo-simple.svg';
import people from '../../../../../packages/assets/people.svg';
import plug from '../../../../../packages/assets/plug.svg';

import { DISCORD_ICONS } from './discord-icons';

const [overrides, setOverrides] = createSignal(new Map<string, string>());
const [generated, setGenerated] = createSignal(new Map<string, string>());
const ASTRAL_ART = new Map([
	['astral_logo', logo],
	['astral_logo-simple', simpleLogo],
	['astral_code', code],
	['astral_people', people],
	['astral_plug', plug],
]);
const ICON_SIZES = [24, 20, 18, 16, 14, 12];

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

function discordFile(name: string): string | undefined {
	return DISCORD_ICONS.has(name) ? `/discord-icons/${name}.png` : undefined;
}

function sizedFile(name: string): string | undefined {
	const stem = name
		.replace(/^ic_mana_/, '')
		.split('_')
		.map((word) => word.charAt(0).toUpperCase() + word.slice(1))
		.join('');
	const size = ICON_SIZES.find((candidate) => DISCORD_ICONS.has(`${stem}Icon_${candidate}px`));

	return size === undefined ? undefined : `/discord-icons/${stem}Icon_${size}px.png`;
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
 * Finds the image to draw for an icon: a direct URL, or the icon pack's replacement.
 * @param value An icon name, `res://` path or URL.
 * @returns The image URL, or undefined to draw the stock shape.
 */
export function iconSource(value: string): string | undefined {
	if (/^(https?|blob):/.test(value)) {
		return value;
	}

	const name = bareName(value);

	return generated().get(name) ?? overrides().get(name);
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
