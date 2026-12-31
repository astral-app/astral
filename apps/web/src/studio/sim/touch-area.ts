import type { TouchedArea, TouchPhase, TouchedFinger } from '~/studio/engine/rust/phone-input.gen';

const PREFIX = 'astral.touch.';

type Pointer = { pointerId: number; clientX: number; clientY: number };

/**
 * Tells whether an addon's node asks for every finger on it.
 * @param identifier The node's identifier.
 * @returns Whether it does.
 */
export function asksForTouches(identifier: unknown): identifier is string {
	return typeof identifier === 'string' && identifier.startsWith(PREFIX);
}

/** Follows the pointers that began on a node that asks for touches, until the last one is lifted. */
export class TouchArea {
	#down = new Set<number>();
	#box: DOMRect;
	readonly area: TouchedArea;

	constructor(
		identifier: string,
		element: Element,
		private readonly scale: number,
	) {
		this.#box = element.getBoundingClientRect();
		this.area = {
			identifier,
			width: this.#box.width / scale,
			height: this.#box.height / scale,
		};
	}

	/** Whether no pointer is down any more. */
	get isOver() {
		return this.#down.size === 0;
	}

	/**
	 * Notes what a pointer did.
	 * @param phase What it did.
	 * @param pointer The pointer.
	 * @returns The finger for the phone, or undefined for a pointer that is not down.
	 */
	follow(phase: TouchPhase, pointer: Pointer): TouchedFinger | undefined {
		if (phase === 'down') {
			this.#down.add(pointer.pointerId);
		} else if (!this.#down.has(pointer.pointerId)) {
			return undefined;
		} else if (phase === 'up') {
			this.#down.delete(pointer.pointerId);
		}

		return {
			id: pointer.pointerId,
			phase,
			x: (pointer.clientX - this.#box.left) / this.scale,
			y: (pointer.clientY - this.#box.top) / this.scale,
		};
	}
}
