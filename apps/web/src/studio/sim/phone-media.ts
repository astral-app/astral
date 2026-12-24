import { cell } from '~/studio/cell';

const cut = cell(false);
const waiting = new Set<() => void>();
let isCut = false;

function isRemote(source: string): boolean {
	const here = globalThis.location?.href;

	if (!URL.canParse(source, here)) {
		return false;
	}

	const url = new URL(source, here);

	return /^https?:$/.test(url.protocol) && url.origin !== globalThis.location?.origin;
}

/**
 * Stops the shown phone from loading pictures, videos and sounds from other servers, or lets it again.
 * @param offline Whether the phone has no connection.
 */
export function cutMedia(offline: boolean) {
	const isBack = isCut && !offline;

	isCut = offline;
	cut.set(offline);

	if (isBack) {
		waiting.forEach((listener) => listener());
	}
}

/**
 * Whether the phone may load something now.
 * @param source Its address.
 * @returns False for another server's while the phone is offline.
 */
export function mayLoad(source: string): boolean {
	return !isCut || !isRemote(source);
}

/**
 * The address an element of the phone's screen loads, which follows the phone's connection.
 * @param source The address of the picture, video or animation.
 * @returns The same address, or an empty string while the phone cannot reach it.
 */
export function reachable(source: string): string {
	return cut.get() && isRemote(source) ? '' : source;
}

/**
 * Listens for the phone's connection to come back.
 * @param listener Loads what could not be loaded.
 */
export function onMediaBack(listener: () => void) {
	waiting.add(listener);
}
