import { cancelFrame, requestFrame } from './phone-window';
import './sheet-slide.css';

import type { DrawSheet } from '~/studio/engine/preview';

import { PICTURE_LOADED } from './gpu-painter';
import { PAGE_IN, PAGE_OUT, PANEL as PANEL_SPRING, SHEET, springTiming } from './motion-curves';
import { boxIn, div, photograph, place } from './photograph';

export type SheetSlide = {
	axis: 'x' | 'y';
	length: number;
	move: (distance: number) => void;
	enter: () => Promise<void>;
	leave: (from: number, velocity?: number) => Promise<void>;
	comeBack: (from: number, velocity?: number) => Promise<void>;
	remove: () => void;
};

const SKIRT_HEIGHT = 40;
const MIN_WAY = 1;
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

	return { frame: [left, top, width, height], radii: [0, 0, 0, 0], dim: null };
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
	const skirt = document.createElement('canvas');
	const carried = div('sheet-slide-carried', [photo, skirt]);
	const dim = div('sheet-slide-dim');
	const sheetWindow = div('sheet-slide-window', [carried]);
	const stage = div('sheet-slide', axis === 'x' ? [sheetWindow] : [dim, carried]);
	const spring = page.querySelector('[data-sheet]') ? SHEET : PANEL_SPRING;
	const length = axis === 'x' ? width : height;
	const shift = axis === 'x' ? 'translateX' : 'translateY';
	let retake = 0;

	function hem() {
		skirt.width = 1;
		skirt.height = 1;
		skirt
			.getContext('2d')
			?.drawImage(photo, Math.min(4, photo.width - 1), photo.height - 1, 1, 1, 0, 0, 1, 1);
	}

	function pictureLoaded() {
		retake ||= requestFrame(() => {
			retake = 0;
			photograph(page, box, photo);
			hem();
		});
	}

	photo.className = 'sheet-slide-photo';
	skirt.className = 'sheet-slide-skirt';
	skirt.style.height = `${SKIRT_HEIGHT}px`;
	hem();
	photo.style.borderRadius = sheet.radii.map((radius) => `${radius}px`).join(' ');
	sheetWindow.style.borderRadius = photo.style.borderRadius;
	dim.style.background = sheet.dim ? cssColor(sheet.dim) : '';
	place(sheetWindow, box);
	place(carried, axis === 'x' ? { ...box, left: 0, top: 0 } : box);
	page.style.opacity = '0';
	page.parentElement.append(stage);
	page.addEventListener(PICTURE_LOADED, pictureLoaded);

	function move(distance: number) {
		carried.style.transform = `${shift}(${distance}px)`;
		dim.style.opacity = `${1 - distance / length}`;
	}

	function slide(from: number, to: number, velocity = 0): Promise<void> {
		const leaving = to > from;
		const way = Math.max(MIN_WAY, Math.abs(to - from));
		const along = ((leaving ? velocity : -velocity) * 1000) / way;
		const page = leaving ? PAGE_OUT : PAGE_IN;
		const timing = axis === 'x' ? page : springTiming(spring, along, leaving);
		const options = { ...timing, fill: 'forwards' } as const;

		dim.animate([{ opacity: 1 - from / length }, { opacity: 1 - to / length }], options);

		return carried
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
		cancelFrame(retake);
		page.removeEventListener(PICTURE_LOADED, pictureLoaded);
		page.style.opacity = '';
		stage.remove();
	}

	return {
		axis,
		length,
		move,
		enter: () => slide(length, 0),
		leave: (from, velocity) => slide(from, length, velocity),
		comeBack: (from, velocity) => slide(from, 0, velocity),
		remove,
	};
}
