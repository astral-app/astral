import { onCleanup } from 'solid-js';
import { phoneWindow, requestFrame } from './phone-window';

const REGION_FLOATS = 12;
const MAX_REGIONS = 16;
const SETTLE_MS = 450;
const RIM_WIDTH = 18;
const BEND = 14;
const FROST = 10;
const TINT = 0.18;
const PANE_MOTIONS = ['animationstart', 'animationend', 'transitionrun', 'transitionend'];
const TINT_SHADE = 0.12;

const panes = new Set<HTMLElement>();
const watchers = new Set<() => void>();
let settleUntil = 0;
let settling = 0;
const listening = new WeakSet<Document>();

function settle() {
	settleUntil = performance.now() + SETTLE_MS;

	if (settling) {
		return;
	}

	const tick = () => {
		watchers.forEach((watch) => watch());
		settling = performance.now() < settleUntil ? requestFrame(tick) : 0;
	};

	settling = requestFrame(tick);
}

function settleWhenPanesMove(event: Event) {
	const moved = event.target;

	if (moved instanceof Node && [...panes].some((pane) => moved.contains(pane))) {
		settle();
	}
}

function listenForMotion() {
	const { document: shown } = phoneWindow();

	if (listening.has(shown)) {
		return;
	}

	listening.add(shown);
	PANE_MOTIONS.forEach((motion) => shown.addEventListener(motion, settleWhenPanesMove, true));
}

/**
 * Makes an element a pane of Liquid Glass: the phone's painter bends and blurs what it drew underneath.
 * @param element The element; its border radius shapes the pane.
 * @returns A function that removes the pane.
 */
export function glassPane(element: HTMLElement): () => void {
	panes.add(element);
	listenForMotion();
	settle();

	return () => {
		panes.delete(element);
		settle();
	};
}

/**
 * Makes a ref callback that turns its element into a glass pane until the component that called this goes away.
 * Call it in a component's body.
 * @returns The ref callback.
 */
export function createGlassRef(): (element: HTMLElement) => void {
	let release: (() => void) | undefined;

	onCleanup(() => release?.());

	return (element) => {
		release?.();
		release = glassPane(element);
	};
}

/**
 * Lets a painter know when glass panes appear, move or go away.
 * @param repaint Called on every frame while panes settle.
 * @returns A function that stops watching.
 */
export function watchGlass(repaint: () => void): () => void {
	watchers.add(repaint);

	return () => watchers.delete(repaint);
}

/**
 * Finds the glass panes lying over a phone's canvas, as the painter takes them.
 * @param canvas The canvas.
 * @returns Twelve numbers per pane: its frame and corner in pixels, then how it bends, blurs and tints.
 */
export function regionsOver(canvas: HTMLCanvasElement): number[] {
	const bounds = canvas.getBoundingClientRect();

	if (bounds.width <= 0 || panes.size === 0) {
		return [];
	}

	const ratio = canvas.width / bounds.width;
	const data: number[] = [];

	for (const pane of panes) {
		if (pane.closest('.android')) {
			continue;
		}

		const rect = pane.getBoundingClientRect();
		const left = Math.max(rect.left, bounds.left);
		const top = Math.max(rect.top, bounds.top);
		const right = Math.min(rect.right, bounds.right);
		const bottom = Math.min(rect.bottom, bounds.bottom);

		if (right <= left || bottom <= top || data.length >= MAX_REGIONS * REGION_FLOATS) {
			continue;
		}

		const style = getComputedStyle(pane);
		const radius = Number.parseFloat(style.borderTopLeftRadius) || 0;
		const strength = Number.parseFloat(style.getPropertyValue('--glass-bend')) || BEND;
		const frost = Number.parseFloat(style.getPropertyValue('--glass-frost')) || FROST;
		const tint = Number.parseFloat(style.getPropertyValue('--glass-tint')) || TINT;
		const shade = Number.parseFloat(style.getPropertyValue('--glass-shade')) || TINT_SHADE;

		data.push(
			(rect.left - bounds.left) * ratio,
			(rect.top - bounds.top) * ratio,
			rect.width * ratio,
			rect.height * ratio,
			radius * ratio,
			RIM_WIDTH,
			strength,
			frost,
			tint,
			shade,
			shade,
			shade,
		);
	}

	return data;
}
