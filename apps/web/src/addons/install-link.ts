import type { Addon } from './types';

import { inForm, linkForm } from './astral-link';

/**
 * The link that installs an addon in the app.
 * @param addon The addon.
 * @returns The astral:// link.
 */
export function installLink(addon: Pick<Addon, 'id' | 'kind'>) {
	return `astral://install/${addon.kind}/${addon.id}`;
}

/**
 * The link an Install button opens, in the form this visitor chose.
 * @param addon The addon.
 * @returns The link.
 */
export const installUrl = (addon: Addon) => inForm(installLink(addon), linkForm());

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
