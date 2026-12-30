import { createSignal } from 'solid-js';

export type Cell<T> = { get(): T; set(value: T): void };

function isObject<T>(value: T): boolean {
	return typeof value === 'object' && value !== null;
}

/**
 * A reactive field for the studio's state classes. Solid 2 shows a write only after the next flush, but this
 * imperative code reads its own writes at once, so the cell keeps the latest value and the signal only tracks.
 * Writing the text, number or flag it already has tells nobody; an object may have changed inside, so that does.
 * @param initial The starting value.
 * @returns The cell.
 */
export function cell<T>(initial: T): Cell<T> {
	let current = initial;
	const [track, notify] = createSignal(0, { ownedWrite: true });

	return {
		get() {
			track();

			return current;
		},
		set(value) {
			if (Object.is(current, value) && !isObject(value)) {
				return;
			}

			current = value;
			notify((count) => count + 1);
		},
	};
}
