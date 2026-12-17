import './reply-swipe.css';

import { REPLY_BACK } from './motion-curves';
import { boxIn, div, photograph, place } from './photograph';

export type ReplySwipe = { move: (distance: number) => void; end: () => boolean };

const SLOP = 10;
const REACH = 80;
const RESISTANCE = 52;
const FLARE = 32;
const COMPOSER_PADDING = 12;

/**
 * How far a message follows a finger: freely up to where it replies, then less and less.
 * @param distance How far the finger moved, in points.
 * @returns How far the message moves.
 */
export function replyTravel(distance: number): number {
	const pulled = Math.max(0, distance - SLOP);

	return pulled <= REACH ? pulled : REACH + RESISTANCE * Math.tanh((pulled - REACH) / RESISTANCE);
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
		travel = replyTravel(distance);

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
		const options = { ...REPLY_BACK, fill: 'forwards' } as const;

		circle.animate([{}, { opacity: 0 }], options);
		gap.animate([{}, { opacity: 0 }], { ...options, delay: REPLY_BACK.duration / 2 });
		void photo
			.animate([{}, { transform: 'translateX(0)' }], options)
			.finished.finally(() => stage.remove());

		return reached;
	}

	move(0);

	return { move, end };
}
