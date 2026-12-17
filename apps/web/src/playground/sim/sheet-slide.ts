import './sheet-slide.css';

import type { DrawSheet } from '~/playground/engine/preview';

import { PICTURE_LOADED } from './gpu-painter';
import { boxIn, div, photograph, place } from './photograph';

export type SheetSlide = {
	axis: 'x' | 'y';
	length: number;
	move: (distance: number) => void;
	enter: () => Promise<void>;
	leave: (from: number) => Promise<void>;
	comeBack: (from: number) => Promise<void>;
	remove: () => void;
};

const CURVE = 'cubic-bezier(0.32, 0.72, 0, 1)';
const DURATION_MS = 450;
const MIN_DURATION_MS = 160;
const PANEL = '[data-phoenix-id="xp-sheet"]';
const COMPOSER = '[data-phoenix-id="composer-floating"]';

function cssColor([red = 0, green = 0, blue = 0, alpha = 0]: number[]): string {
	return `rgb(${red * 255} ${green * 255} ${blue * 255} / ${alpha})`;
}

function panelOn(page: HTMLElement): DrawSheet | undefined {
	const panel = page.querySelector(PANEL);

	if (!panel) {
		return undefined;
	}

	const { left, top, width, height } = boxIn(page, page.querySelector(COMPOSER) ?? panel);

	return { frame: [left, top, width, height], radii: [], dim: null };
}

/**
 * Finds the top sheet drawn on a screen, or the panel that takes the keyboard's place and lifts the composer.
 * @param page The screen.
 * @returns The sheet, or undefined when the screen has none.
 */
export function sheetOn(page: HTMLElement): DrawSheet | undefined {
	const held = [...page.querySelectorAll<HTMLElement>('[data-sheet]')].at(-1)?.dataset.sheet;

	return held === undefined ? panelOn(page) : JSON.parse(held);
}

/**
 * Lifts a screen's sheet off what it covers, so only the sheet moves while the screen below dims.
 * The sheet is photographed once and its screen stays hidden until the slide is removed.
 * @param page The screen holding the sheet.
 * @param axis Whether the sheet rises from below, or a page slides in sideways inside the sheet.
 * @returns What moves the sheet, or null when the screen has none.
 */
export function liftSheet(page: HTMLElement, axis: 'x' | 'y' = 'y'): SheetSlide | null {
	const sheet = sheetOn(page);

	if (!sheet || !page.parentElement) {
		return null;
	}

	const [left, top, width] = sheet.frame;
	const height = page.offsetHeight - top;
	const box = { left, top, width, height };
	const photo = photograph(page, box);
	const dim = div('sheet-slide-dim');
	const sheetWindow = div('sheet-slide-window', [photo]);
	const stage = div('sheet-slide', axis === 'x' ? [sheetWindow] : [dim, photo]);
	const length = axis === 'x' ? width : height;
	const shift = axis === 'x' ? 'translateX' : 'translateY';
	let retake = 0;

	function pictureLoaded() {
		retake ||= requestAnimationFrame(() => {
			retake = 0;
			photograph(page, box, photo);
		});
	}

	photo.className = 'sheet-slide-photo';
	photo.style.borderRadius = sheet.radii.map((radius) => `${radius}px`).join(' ');
	sheetWindow.style.borderRadius = photo.style.borderRadius;
	dim.style.background = sheet.dim ? cssColor(sheet.dim) : '';
	place(sheetWindow, box);
	place(photo, axis === 'x' ? { ...box, left: 0, top: 0 } : box);
	page.style.opacity = '0';
	page.parentElement.append(stage);
	page.addEventListener(PICTURE_LOADED, pictureLoaded);

	function move(distance: number) {
		photo.style.transform = `${shift}(${distance}px)`;
		dim.style.opacity = `${1 - distance / length}`;
	}

	function slide(from: number, to: number): Promise<void> {
		const share = Math.abs(to - from) / length;
		const duration = Math.max(MIN_DURATION_MS, DURATION_MS * share);
		const options = { duration, easing: CURVE, fill: 'forwards' } as const;

		dim.animate([{ opacity: 1 - from / length }, { opacity: 1 - to / length }], options);

		return photo
			.animate(
				[{ transform: `${shift}(${from}px)` }, { transform: `${shift}(${to}px)` }],
				options,
			)
			.finished.then(
				() => undefined,
				() => undefined,
			);
	}

	function remove() {
		cancelAnimationFrame(retake);
		page.removeEventListener(PICTURE_LOADED, pictureLoaded);
		page.style.opacity = '';
		stage.remove();
	}

	return {
		axis,
		length,
		move,
		enter: () => slide(length, 0),
		leave: (from) => slide(from, length),
		comeBack: (from) => slide(from, 0),
		remove,
	};
}
