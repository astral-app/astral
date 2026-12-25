import { paintNow } from './gpu-painter';
import { phoneWindow } from './phone-window';

/**
 * The canvas the GPU painter draws the simulated phone on, if one is showing.
 * @returns The canvas.
 */
export function phoneCanvas(): HTMLCanvasElement | undefined {
	const shown = phoneWindow().document;

	return [...shown.querySelectorAll<HTMLCanvasElement>('canvas.phoenix-gpu')].find(
		(canvas) => getComputedStyle(canvas).visibility !== 'hidden',
	);
}

/**
 * A small PNG of the simulated phone's screen as it is now.
 * @param width The picture's width in pixels.
 * @returns A data URL, or null when no phone is showing.
 */
export function phoneSnapshot(width: number): string | null {
	const source = phoneCanvas();

	if (!source || source.width === 0) {
		return null;
	}

	const picture = document.createElement('canvas');
	picture.width = width;
	picture.height = Math.round((source.height / source.width) * width);
	paintNow(source);
	picture.getContext('2d')?.drawImage(source, 0, 0, picture.width, picture.height);

	return picture.toDataURL('image/png');
}
