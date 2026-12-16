import './reply-swipe.css';

import { paintNow } from './gpu-painter';

export type ReplySwipe = { move: (distance: number) => void; end: () => boolean };

type Box = { left: number; top: number; width: number; height: number };

const REACH = 64;
const FREE_TRAVEL = 72;
const RESISTANCE = 0.2;
const FLARE = 32;
const COMPOSER_PADDING = 12;
const RETURN_MS = 220;
const RETURN_CURVE = 'cubic-bezier(0.2, 0.9, 0.25, 1)';

function boxIn(page: HTMLElement, element: Element): Box {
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

function div(name: string, children: Element[] = []): HTMLDivElement {
	const element = document.createElement('div');

	element.className = name;
	element.append(...children);

	return element;
}

function place(element: HTMLElement, { left, top, width, height }: Box) {
	Object.assign(element.style, {
		left: `${left}px`,
		top: `${top}px`,
		width: `${width}px`,
		height: `${height}px`,
	});
}

function photograph(page: HTMLElement, row: Box): HTMLCanvasElement {
	const scale = window.devicePixelRatio || 1;
	const photo = document.createElement('canvas');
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

/**
 * Starts sliding a message to the left, which uncovers Discord's reply arrow.
 * The row is photographed off the canvas once, so the finger only moves that picture.
 * @param page The screen holding the message.
 * @param row The message's hit box.
 * @param composer The text field, which covers the end of the list.
 * @returns What moves the message and lets it go; letting go tells whether it went far enough to reply.
 */
export function startReplySwipe(
	page: HTMLElement,
	row: Element,
	composer: Element | null,
): ReplySwipe {
	const list = boxIn(page, row.closest('.phoenix-gpu-scroller') ?? page);
	const bottom = Math.min(
		list.top + list.height,
		composer ? boxIn(page, composer).top - COMPOSER_PADDING : Number.POSITIVE_INFINITY,
	);
	const box = boxIn(page, row);
	const arrow = div('reply-swipe-arrow');
	const circle = div('reply-swipe-circle', [arrow]);
	const photo = photograph(page, box);
	const gap = div('reply-swipe-gap');
	const stage = div('reply-swipe', [gap, circle, photo]);
	const inside = { ...box, left: box.left - list.left, top: box.top - list.top };
	let travel = 0;

	photo.className = 'reply-swipe-row';
	place(stage, { ...list, height: bottom - list.top });
	place(photo, inside);
	place(gap, inside);
	page.append(stage);

	function move(distance: number) {
		const beyond = Math.max(0, distance - FREE_TRAVEL);

		travel = Math.max(0, Math.min(distance, FREE_TRAVEL) + beyond * RESISTANCE);

		const progress = Math.min(1, travel / REACH);

		photo.style.transform = `translateX(${-travel}px)`;
		gap.style.setProperty('--open', `${Math.min(1, travel / FLARE)}`);
		gap.style.setProperty('--gap', `${travel}px`);
		circle.style.left = `${inside.left + inside.width - travel / 2}px`;
		circle.style.top = `${inside.top + inside.height / 2}px`;
		circle.classList.toggle('reached', travel >= REACH);
		arrow.style.transform = `rotate(${90 * (1 - progress)}deg)`;
		arrow.style.opacity = `${0.35 + 0.45 * progress}`;
	}

	function end(): boolean {
		const reached = travel >= REACH;
		const options = { duration: RETURN_MS, easing: RETURN_CURVE, fill: 'forwards' } as const;

		circle.animate([{}, { opacity: 0 }], options);
		gap.animate([{}, { opacity: 0 }], { ...options, delay: RETURN_MS / 2 });
		void photo
			.animate([{}, { transform: 'translateX(0)' }], options)
			.finished.finally(() => stage.remove());

		return reached;
	}

	move(0);

	return { move, end };
}
