import type { PhoenixFrame } from '~/studio/engine/preview';

/**
 * Where a video or shader goes. One out of sight stays parked, so scrolling costs nothing for it.
 * @param frame Its place on the screen.
 * @param seen Whether any of it shows.
 * @returns The style.
 */
export function placed([x, y, width, height]: PhoenixFrame, seen: boolean): string {
	const size = `width:${width}px;height:${height}px`;

	return seen ? `${size};transform:translate(${x}px,${y}px)` : `${size};visibility:hidden`;
}
