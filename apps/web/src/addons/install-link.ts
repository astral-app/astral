import { createSignal } from 'solid-js';

import type { Addon } from './catalog';

const DISCORD_LINKS = 'astral.discord-links';
const ASTRAL_FORM = 'astral://';
const DISCORD_FORM = 'discord://app/astral/';

const [throughDiscord, setThroughDiscord] = createSignal(false);

export { throughDiscord };

/** Reads the choice a visit made before. Call it in the browser, never while prerendering. */
export function restoreLinkForm() {
	setThroughDiscord(localStorage.getItem(DISCORD_LINKS) !== null);
}

/**
 * Chooses which app the Install buttons open.
 * @param discord True for Discord's own link type, which a jailbroken iPhone needs.
 */
export function openThroughDiscord(discord: boolean) {
	if (discord) {
		localStorage.setItem(DISCORD_LINKS, '');
	} else {
		localStorage.removeItem(DISCORD_LINKS);
	}

	setThroughDiscord(discord);
}

/**
 * The link that installs an addon in the app.
 * @param addon The addon.
 * @param discord True to use Discord's own link type.
 * @returns The link.
 */
export function installLink(addon: Pick<Addon, 'id' | 'kind'>, discord: boolean) {
	return `${discord ? DISCORD_FORM : ASTRAL_FORM}install/${addon.kind}/${addon.id}`;
}

/**
 * The link an Install button opens, in the form this visitor chose.
 * @param addon The addon.
 * @returns The link.
 */
export const installUrl = (addon: Addon) => installLink(addon, throughDiscord());

/**
 * Tells an iPhone or iPad from every other device; an iPad calls itself a Mac.
 * @param device The browser's user agent and touch points.
 * @returns True for iOS and iPadOS.
 */
export function isApplePhone(device: Pick<Navigator, 'userAgent' | 'maxTouchPoints'>) {
	return (
		/iPhone|iPad|iPod/.test(device.userAgent) ||
		(device.userAgent.includes('Macintosh') && device.maxTouchPoints > 1)
	);
}
