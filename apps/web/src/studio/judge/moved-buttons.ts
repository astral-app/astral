import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixFrames, PhoenixNode } from '~/studio/engine/preview';
import { childPath } from '~/studio/sim/phoenix-path';

/** How long a usual person takes from seeing a button to pressing it, by the Model Human Processor. */
export const USUAL_MS = 240;
/** How long a slow one takes, with every step at the long end of its range. */
export const SLOWEST_MS = 470;
const OWN_TAP_MS = 100;
const SAME_PLACE = 2;
const KEPT_CHANGES = 24;

export type Box = { left: number; top: number; right: number; bottom: number };
export type Button = { id: number; name: string; box: Box };
export type Layout = { tree: PhoenixNode; frames: PhoenixFrames };
export type Point = { x: number; y: number };

type Change = { at: number; before: Button[]; after: Button[]; arrived: number[] };

/** A tap that landed on a button which was not there yet when the person aimed. */
export type MovedTap = {
	aimed: Button;
	hit: Button;
	/** How long before the tap the screen changed, in milliseconds. */
	late: number;
	/** The nodes that came or changed their height then. */
	arrived: number[];
	before: Button[];
	after: Button[];
	point: Point;
};

function heightsIn({ tree, frames }: Layout): Map<number, number> {
	const heights = new Map<number, number>();

	function visit(node: ScreenNode, path: string) {
		const frame = frames[path];

		if (frame) {
			heights.set(node.id, frame[3]);
		}

		node.children.forEach((child, index) => visit(child, childPath(path, index)));
	}

	visit(tree as ScreenNode, '');

	return heights;
}

/**
 * Finds what came to a screen or changed its height when it was laid out again.
 * @param before The screen as it was.
 * @param after The screen that replaced it.
 * @returns The ids of those nodes, the outermost first.
 */
export function arrivedIn(before: Layout, after: Layout): number[] {
	const known = heightsIn(before);

	return [...heightsIn(after)]
		.filter(([id, height]) => known.get(id) !== height)
		.map(([id]) => id);
}

function holds({ box }: Button, { x, y }: Point): boolean {
	return x >= box.left && x < box.right && y >= box.top && y < box.bottom;
}

function under(buttons: Button[], point: Point): Button | undefined {
	return buttons.findLast((button) => holds(button, point));
}

function inPlace(button: Button, buttons: Button[]): boolean {
	const same = buttons.find(({ id }) => id === button.id);

	return (
		same !== undefined &&
		Math.abs(same.box.left - button.box.left) <= SAME_PLACE &&
		Math.abs(same.box.top - button.box.top) <= SAME_PLACE
	);
}

/** The last few times the buttons of the open screen changed their places. */
export class ButtonHistory {
	#changes: Change[] = [];
	#page: number | undefined;
	#tappedAt = -Infinity;

	/**
	 * Notes that a screen was drawn again.
	 * @param page The screen.
	 * @param change When it was, and where its buttons were before and are now.
	 */
	changed(page: number, change: Change) {
		if (page !== this.#page) {
			this.#page = page;
			this.#changes = [];
		}

		if (change.at - this.#tappedAt >= OWN_TAP_MS) {
			this.#changes = [...this.#changes, change].slice(-KEPT_CHANGES);
		} else {
			this.#changes = [];
		}
	}

	/**
	 * Notes a tap, and looks for the button that was under the finger when the person aimed.
	 * @param page The screen it landed on.
	 * @param button The button that took it.
	 * @param point Where it landed.
	 * @param at When the finger touched the glass.
	 * @param now The buttons as they lie now.
	 * @returns What the person aimed at and hit, or undefined when nothing moved in between.
	 */
	tapped(
		page: number,
		button: number,
		point: Point,
		at: number,
		now: Button[],
	): MovedTap | undefined {
		this.#tappedAt = at;

		const hit = now.find(({ id }) => id === button);

		if (page !== this.#page || !hit) {
			return undefined;
		}

		for (const change of this.#changes.toReversed()) {
			const late = at - change.at;

			if (late > SLOWEST_MS || !inPlace(hit, change.after)) {
				return undefined;
			}

			const { before, after, arrived } = change;
			const aimed = under(before, point);

			if (aimed && aimed.id !== hit.id) {
				return { aimed, hit, late: Math.max(0, late), arrived, before, after, point };
			}

			if (!inPlace(hit, before)) {
				return undefined;
			}
		}

		return undefined;
	}
}
