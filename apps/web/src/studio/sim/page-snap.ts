import type { PhonePlatform } from '../session';
import { androidFling } from './android-fling';
import { bounced } from './list-bounce';
import { requestFrame } from './phone-window';

/** Where a set of pages stands: its offset, the furthest it goes, and the length of a page. */
export type Paged = { at: number; room: number; page: number };

type Turn = { from: number; to: number; velocity: number; platform: PhonePlatform };

const FLICK: Record<PhonePlatform, number> = { ios: 0.3, android: 0.05 };
const ANDROID_TURN_MS = 250;
const IOS_RATE = 10.7 / 1000;
const IOS_TURN_MS = 700;
const ARRIVED = 0.3;

function nextTo({ at, page }: Paged, velocity: number): number {
	const place = at / page;

	return velocity > 0 ? Math.ceil(place) : Math.floor(place);
}

function thrownTo(paged: Paged, velocity: number): number {
	const { at, room, page } = paged;
	const place = at / page;
	const landing = Math.max(0, Math.min(room, at + androidFling(velocity).distance)) / page;
	const before = Math.floor(place) - (velocity < 0 && Number.isInteger(place) ? 1 : 0);
	const after = Math.ceil(place) + (velocity > 0 && Number.isInteger(place) ? 1 : 0);

	if (velocity > 0 && Math.round(landing) > before) {
		return after;
	}

	return velocity < 0 && Math.round(landing) < after ? before : Math.round(place);
}

/**
 * The offset at which a set of pages comes to rest when a finger lets go of it.
 * @param paged Where it stands.
 * @param velocity How fast it scrolls in points per millisecond, above zero towards its end.
 * @param platform The phone, as Android also weighs how far the throw would carry.
 * @returns The offset of a page.
 */
export function restingPage(paged: Paged, velocity: number, platform: PhonePlatform): number {
	const { at, room, page } = paged;
	const index =
		Math.abs(velocity) < FLICK[platform]
			? Math.round(at / page)
			: (platform === 'android' ? thrownTo : nextTo)(paged, velocity);

	return Math.max(0, Math.min(room, index * page));
}

/**
 * Where a set of pages stands while it turns to the page it rests on.
 * @param turn Where it started, where it goes, and how fast it was let go.
 * @param elapsed Milliseconds since then.
 * @returns The offset now.
 */
export function turned({ from, to, velocity, platform }: Turn, elapsed: number): number {
	if (platform === 'android') {
		const share = Math.max(0, Math.min(1, elapsed / ANDROID_TURN_MS));

		return from + (to - from) * (0.5 - Math.cos(share * Math.PI) / 2);
	}

	const left = from - to;
	const fastest = IOS_RATE * Math.abs(left);
	const speed = velocity * left < 0 ? Math.max(-fastest, Math.min(fastest, velocity)) : 0;

	return elapsed >= IOS_TURN_MS ? to : to + bounced(left, speed, Math.max(0, elapsed));
}

/**
 * Reads where a set of pages stands.
 * @param element The scroller.
 * @returns Its pages, or undefined when it scrolls freely.
 */
export function pagesOf(element: HTMLElement): Paged | undefined {
	const page = Number(element.dataset.page);

	return page > 0
		? { at: element.scrollLeft, room: element.scrollWidth - element.clientWidth, page }
		: undefined;
}

/**
 * Turns a set of pages to the one it rests on.
 * @param element The scroller.
 * @param velocity How fast it scrolls in points per millisecond, above zero towards its end.
 * @param platform The phone whose movement it follows.
 * @param next Keeps the frame request, so a touch can stop it.
 * @param arrived Hears which page it rests on.
 */
export function turnToPage(
	element: HTMLElement,
	velocity: number,
	platform: PhonePlatform,
	next: (frame: number) => void,
	arrived: (page: number) => void,
) {
	const paged = pagesOf(element);

	if (!paged) {
		return;
	}

	const { page } = paged;
	const to = restingPage(paged, velocity, platform);
	const turn = { from: paged.at, to, velocity, platform };
	const started = performance.now();

	function step(now: number) {
		const at = turned(turn, now - started);
		const rests = Math.abs(at - to) < ARRIVED;

		element.scrollLeft = rests ? to : at;

		if (rests) {
			arrived(Math.round(to / page));
		} else if (element.isConnected) {
			next(requestFrame(step));
		}
	}

	next(requestFrame(step));
}
