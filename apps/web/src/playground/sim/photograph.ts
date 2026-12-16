import { paintNow } from './gpu-painter';

/** A part of a screen, in its points. */
export type Box = { left: number; top: number; width: number; height: number };

/**
 * Measures an element inside a screen.
 * @param page The screen.
 * @param element The element.
 * @returns Its box in the screen's points.
 */
export function boxIn(page: HTMLElement, element: Element): Box {
	const outer = page.getBoundingClientRect();
	const inner = element.getBoundingClientRect();
	const points = page.offsetWidth / outer.width;

	return {
		left: (inner.left - outer.left) * points,
		top: (inner.top - outer.top) * points,
		width: inner.width * points,
		height: inner.height * points,
	};
}

/**
 * Creates a div.
 * @param name Its class.
 * @param children What it holds.
 * @returns The div.
 */
export function div(name: string, children: Element[] = []): HTMLDivElement {
	const element = document.createElement('div');

	element.className = name;
	element.append(...children);

	return element;
}

/**
 * Puts an element at a box.
 * @param element The element.
 * @param box The box in points.
 */
export function place(element: HTMLElement, { left, top, width, height }: Box) {
	Object.assign(element.style, {
		left: `${left}px`,
		top: `${top}px`,
		width: `${width}px`,
		height: `${height}px`,
	});
}

/**
 * Copies a part of a drawn screen, so it can move without being drawn again.
 * @param page The screen.
 * @param row The part, in the screen's points.
 * @param photo The canvas to draw on, for taking the same picture again.
 * @returns The canvas holding the picture.
 */
export function photograph(
	page: HTMLElement,
	row: Box,
	photo = document.createElement('canvas'),
): HTMLCanvasElement {
	const scale = window.devicePixelRatio || 1;
	const context = photo.getContext('2d');

	photo.width = Math.round(row.width * scale);
	photo.height = Math.round(row.height * scale);

	if (!context) {
		return photo;
	}

	context.scale(scale, scale);
	context.translate(-row.left, -row.top);

	for (const drawn of page.querySelectorAll<HTMLCanvasElement>('canvas.phoenix-gpu')) {
		for (const video of drawn.parentElement?.querySelectorAll('video') ?? []) {
			const box = boxIn(page, video);

			context.drawImage(video, box.left, box.top, box.width, box.height);
		}

		paintNow(drawn);
		context.drawImage(drawn, 0, 0, drawn.offsetWidth, drawn.offsetHeight);
	}

	return photo;
}
