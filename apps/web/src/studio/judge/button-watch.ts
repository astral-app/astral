import { createSignal } from 'solid-js';

import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixNode } from '~/studio/engine/preview';
import { nodeOf } from '~/studio/sim/drawn-nodes';

import { arrivedIn, ButtonHistory, type Button, type Layout, type MovedTap } from './moved-buttons';

const DRAWN = '.phoenix-screen *';
const LONGEST_NAME = 32;

const [movedTap, setMovedTap] = createSignal<MovedTap | undefined>(undefined, { ownedWrite: true });

export {
	/** The last tap that landed on a button which moved under the finger. */
	movedTap,
	/** Forgets that tap, or notes another. */
	setMovedTap,
};

type Watched = {
	/** The element a page is drawn in. */
	root: (page: number) => HTMLElement | undefined;
	/** The nodes of a page that take taps. */
	taps: (page: number) => readonly number[];
};

type Pending = { before: Button[]; arrived: number[] };

function wordsIn(node: PhoenixNode): string | undefined {
	const { accessibilityLabel, text } = node.props;
	const own = [accessibilityLabel, text].find(
		(words): words is string => typeof words === 'string' && words.trim() !== '',
	);

	return own?.trim() ?? node.children.map(wordsIn).find(Boolean);
}

function nameOf(node: PhoenixNode): string {
	const words = wordsIn(node) ?? 'a button';

	return words.length > LONGEST_NAME ? `${words.slice(0, LONGEST_NAME)}…` : words;
}

/** Watches where the buttons of the phone's pages lie, to find taps that hit one which had just moved there. */
export class ButtonWatch {
	readonly #watched: Watched;
	readonly #history = new ButtonHistory();
	readonly #layouts = new Map<string, Layout>();
	readonly #pending = new Map<number, Pending>();
	#known: ReadonlySet<number> = new Set();

	/** @param watched How to reach the drawn pages. */
	constructor(watched: Watched) {
		this.#watched = watched;
	}

	#buttons(page: number): Button[] {
		const taps = new Set(this.#watched.taps(page));
		const known = this.#known;
		const drawn = this.#watched.root(page)?.querySelectorAll(DRAWN) ?? [];

		this.#known = taps;

		return [...drawn].flatMap((element) => {
			const node = nodeOf(element) as ScreenNode | undefined;

			if (!node || !(taps.has(node.id) || known.has(node.id))) {
				return [];
			}

			const { left, top, right, bottom } = element.getBoundingClientRect();

			return [{ id: node.id, name: nameOf(node), box: { left, top, right, bottom } }];
		});
	}

	/**
	 * Notes that a layer of a page was laid out again, while the old one is still drawn.
	 * @param page The page.
	 * @param layer The layer's position, bottom first.
	 * @param layout The layer as it will be drawn.
	 */
	laidOut(page: number, layer: number, layout: Layout) {
		const name = `${page}:${layer}`;
		const last = this.#layouts.get(name);

		this.#layouts.set(name, layout);

		if (!last) {
			return;
		}

		const pending = this.#pending.get(page) ?? { before: this.#buttons(page), arrived: [] };

		this.#pending.set(page, {
			...pending,
			arrived: [...pending.arrived, ...arrivedIn(last, layout)],
		});
	}

	/**
	 * Notes that a page was drawn again.
	 * @param page The page.
	 */
	painted(page: number) {
		const pending = this.#pending.get(page);

		if (pending) {
			this.#pending.delete(page);
			this.#history.changed(page, {
				...pending,
				at: performance.now(),
				after: this.#buttons(page),
			});
		}
	}

	/**
	 * Notes a tap on a button and says so when the button had just moved under the finger.
	 * @param page The page.
	 * @param button The button's node.
	 * @param point Where the finger landed.
	 * @param at When it touched the glass.
	 */
	tapped(page: number, button: number, point: { x: number; y: number }, at: number) {
		const moved = this.#history.tapped(page, button, point, at, this.#buttons(page));

		if (moved) {
			setMovedTap(moved);
		}
	}
}
