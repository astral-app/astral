import './media-flight.css';

import { between, covering, dragged } from './flight-path';
import { springTiming, type Spring } from './motion-curves';
import { nodeOf } from './phoenix-inspector';
import { boxIn, div, photograph, place, type Box } from './photograph';
import type { SheetSlide } from './sheet-slide';

const CONTENT = 'viewer-content-';
const FLIGHT: Spring = { stiffness: 320, damping: 30 };
const APPEAR_SHARE = 0.55;
const STEPS = 30;

/** Where the picture is between the chat and the full screen. */
type Leg = { box: Box; radius: number; dim: number };

function idOf(element: Element): string {
	const id = nodeOf(element)?.props.accessibilityId;

	return typeof id === 'string' ? id : '';
}

function isPicture(element: Element): boolean {
	const id = idOf(element);

	return id.startsWith(CONTENT) && /\d$/.test(id);
}

function shownPicture(page: HTMLElement): HTMLElement | undefined {
	return [...page.querySelectorAll<HTMLElement>('*')].filter(isPicture).find((element) => {
		const { left, width } = boxIn(page, element);
		const middle = left + width / 2;

		return middle >= 0 && middle <= page.offsetWidth;
	});
}

function sourceOf(picture: Element, below: HTMLElement): HTMLElement | undefined {
	const key = nodeOf(picture)?.props.key;

	return [...below.querySelectorAll<HTMLElement>('*')].find((element) => idOf(element) === key);
}

function frames(from: Leg, to: Leg, aspect: number) {
	const window: Keyframe[] = [];
	const photo: Keyframe[] = [];

	for (let step = 0; step <= STEPS; step += 1) {
		const share = step / STEPS;
		const box = between(from.box, to.box, share);
		const inside = covering(box, aspect);

		window.push({
			transform: `translate(${box.left}px, ${box.top}px)`,
			width: `${box.width}px`,
			height: `${box.height}px`,
			borderRadius: `${from.radius + (to.radius - from.radius) * share}px`,
		});
		photo.push({
			transform: `translate(${inside.left}px, ${inside.top}px)`,
			width: `${inside.width}px`,
			height: `${inside.height}px`,
		});
	}

	return { window, photo };
}

/**
 * Carries the picture of the full-screen viewer between the chat and its place on the screen.
 * @param page The viewer's screen.
 * @param below The screen it opened from.
 * @returns What moves the picture, or null when the viewer shows none.
 */
export function liftMedia(page: HTMLElement, below: HTMLElement): SheetSlide | null {
	const picture = shownPicture(page);

	if (!picture || !page.parentElement) {
		return null;
	}

	const full = boxIn(page, picture);
	const source = sourceOf(picture, below);
	const small = source && boxIn(below, source);
	const radius = Number((source && nodeOf(source)?.props.radius) ?? 0);
	const rest: Leg = { box: full, radius: 0, dim: 1 };
	const home: Leg = small
		? { box: small, radius: Math.min(radius, small.width / 2), dim: 0 }
		: {
				box: { ...full, top: page.offsetHeight },
				radius: 0,
				dim: 0,
			};
	const isEntering = page.style.opacity === '0';
	const photo = isEntering && source && small ? photograph(below, small) : photograph(page, full);
	const aspect = photo.width / Math.max(1, photo.height);
	const dim = div('media-flight-dim');
	const carried = div('media-flight-picture', [photo]);
	const hole = small && div('media-flight-hole');
	const stage = div('media-flight', [...(hole ? [hole] : []), dim, carried]);

	if (hole && small) {
		place(hole, small);
		hole.style.borderRadius = `${home.radius}px`;
	}

	photo.className = 'media-flight-photo';
	page.style.opacity = '0';
	page.parentElement.append(stage);

	function put({ box, radius: round, dim: dark }: Leg) {
		const inside = covering(box, aspect);

		Object.assign(carried.style, {
			transform: `translate(${box.left}px, ${box.top}px)`,
			width: `${box.width}px`,
			height: `${box.height}px`,
			borderRadius: `${round}px`,
		});
		Object.assign(photo.style, {
			transform: `translate(${inside.left}px, ${inside.top}px)`,
			width: `${inside.width}px`,
			height: `${inside.height}px`,
		});
		dim.style.opacity = `${dark}`;
	}

	function move(distance: number) {
		put({ ...rest, ...dragged(full, distance) });
	}

	function legAt(distance: number): Leg {
		return { ...rest, ...dragged(full, distance) };
	}

	async function fly(from: Leg, to: Leg, stops = false) {
		const options = { ...springTiming(FLIGHT, 0, stops), fill: 'forwards' } as const;
		const moving = frames(from, to, aspect);

		put(to);
		photo.animate(moving.photo, options);
		dim.animate([{ opacity: from.dim }, { opacity: to.dim }], options);

		await carried.animate(moving.window, options).finished.catch(() => undefined);
	}

	async function enter() {
		const appears = springTiming(FLIGHT).duration;

		page.animate([{ opacity: 0 }, { opacity: 1 }], {
			delay: appears * APPEAR_SHARE,
			duration: appears * (1 - APPEAR_SHARE),
			fill: 'forwards',
		});
		await fly(home, rest);
	}

	function remove() {
		stage.remove();

		for (const animation of page.getAnimations()) {
			animation.cancel();
		}

		page.style.opacity = '';
	}

	put(isEntering ? home : rest);

	return {
		axis: 'y',
		length: page.offsetHeight / 2,
		move,
		enter,
		leave: (from) => fly(legAt(from), home, true),
		comeBack: (from) => fly(legAt(from), rest),
		remove,
	};
}
