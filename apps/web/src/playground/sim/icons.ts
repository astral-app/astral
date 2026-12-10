import { createSignal } from 'solid-js';

const [overrides, setOverrides] = createSignal(new Map<string, string>());

// Discord's icon images aren't in the repository; Liquid Glass redraws each one, so its shapes stand in as masks.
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
	return value.replace(/^res:\/\//, '').replace(/(@\dx)?\.png$/, '');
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

	return overrides().get(bareName(value));
}

/**
 * The stand-in shape for one of Discord's icons, drawn as a mask in the icon's tint.
 * @param value An icon name or `res://` path.
 * @returns The mask image's URL, or undefined for an unknown icon.
 */
export function stockIcon(value: string): string | undefined {
	return stock.get(bareName(value));
}
