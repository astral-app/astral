import { requestFrame } from './phone-window';
import { isField } from './field';

type Places = {
	page: () => HTMLElement | undefined;
	route: () => string;
	idOf: (element: Element) => number | undefined;
};

type Visited = { id: number; says: string };

const STOPS = '[data-stop], input, textarea';
const REMEMBERED = 20;
const NEXT = new Set(['ArrowRight', 'ArrowDown']);
const PREVIOUS = new Set(['ArrowLeft', 'ArrowUp']);

/**
 * Where a key moves among a screen's stops.
 * @param key The pressed key.
 * @param at The place of the stop that has focus, -1 for none.
 * @param count How many stops there are.
 * @returns The place to move to, or undefined for a key that does not move.
 */
export function placeAfter(key: string, at: number, count: number): number | undefined {
	if (count === 0) {
		return undefined;
	}

	if (NEXT.has(key)) {
		return Math.min(at + 1, count - 1);
	}

	if (PREVIOUS.has(key)) {
		return Math.max(at - 1, 0);
	}

	return { Home: 0, End: count - 1 }[key];
}

function orderOf(element: Element): number {
	return Number(element.closest<HTMLElement>('[data-order]')?.dataset.order);
}

function sayingOf(element: Element): string {
	return `${element.getAttribute('role')} ${element.getAttribute('aria-label') ?? element.textContent}`;
}

/** Keeps the keyboard's place on the phone while its screen changes under it. */
export class PhoneFocus {
	private trails = new Map<string, Visited[]>();
	private inside = false;

	constructor(private places: Places) {}

	/** Whether the keyboard is on the phone. */
	get isInside(): boolean {
		return this.inside;
	}

	/**
	 * The stops of the front page, in the order of its node tree, which the canvas draws in another.
	 * @returns The elements.
	 */
	stops(): HTMLElement[] {
		return [...(this.places.page()?.querySelectorAll<HTMLElement>(STOPS) ?? [])]
			.filter((element) => !element.closest('[aria-hidden="true"]'))
			.sort((left, right) => orderOf(left) - orderOf(right));
	}

	/**
	 * Notes that something on the phone got focus.
	 * @param element The element.
	 */
	entered(element: HTMLElement) {
		this.inside = element.matches(':focus-visible');

		const id = this.places.idOf(element);
		const route = this.places.route();

		if (id !== undefined) {
			const trail = this.trail().filter((past) => past.id !== id);

			this.trails.set(route, [...trail, { id, says: sayingOf(element) }].slice(-REMEMBERED));
		}
	}

	/**
	 * Notes that something on the phone lost focus, unless its page left or the screen has it no more.
	 * @param element The element.
	 * @param next What has focus now.
	 */
	left(element: HTMLElement, next: EventTarget | null) {
		if (next !== null) {
			return;
		}

		queueMicrotask(() => {
			if (this.stops().includes(element)) {
				this.inside = false;
			} else {
				this.keepSoon();
			}
		});
	}

	/**
	 * Notes that focus moved off the phone.
	 */
	gone() {
		this.inside = false;
	}

	/**
	 * Moves focus as a key asks.
	 * @param key The pressed key.
	 * @param from The element that has focus.
	 * @returns Whether the key moves.
	 */
	move(key: string, from: Element): boolean {
		const stops = this.stops();
		const place = placeAfter(
			key,
			stops.findIndex((stop) => stop === from),
			stops.length,
		);

		if (place === undefined) {
			return false;
		}

		stops[place]?.focus();

		return true;
	}

	/** Puts focus where it last was on the front page, or on its first stop. */
	arrive() {
		const stops = this.stops();
		const before = this.trail()
			.toReversed()
			.map((visited) => this.find(stops, visited))
			.find((stop) => stop !== undefined);

		(before ?? stops.find((stop) => !isField(stop)) ?? stops[0])?.focus();
	}

	/** Does the same as `keep`, once the screen that is being drawn stands. */
	keepSoon() {
		requestFrame(() => this.keep());
	}

	/** Brings focus back to the row it was on after the screen changed under it. */
	keep() {
		const page = this.places.page();
		const active = page?.ownerDocument.activeElement;

		if (!this.inside || (isField(active) && page?.contains(active))) {
			return;
		}

		const isPlaced =
			active instanceof HTMLElement &&
			this.stops().includes(active) &&
			this.places.idOf(active) === this.trail().at(-1)?.id;

		if (!isPlaced) {
			this.arrive();
		}
	}

	private trail(): Visited[] {
		return this.trails.get(this.places.route()) ?? [];
	}

	private find(stops: HTMLElement[], { id, says }: Visited): HTMLElement | undefined {
		const presses = stops.filter((stop) => !isField(stop));
		const same = presses.find((stop) => this.places.idOf(stop) === id);

		return same && sayingOf(same) === says
			? same
			: (presses.find((stop) => sayingOf(stop) === says) ?? same);
	}
}
