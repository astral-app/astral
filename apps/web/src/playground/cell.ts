import { createSignal } from 'solid-js';

export type Cell<T> = { get(): T; set(value: T): void };

/**
 * A reactive field for the playground's state classes. Solid 2 shows a write only after the next flush, but this
 * imperative code reads its own writes at once, so the cell keeps the latest value and the signal only tracks.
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
			current = value;
			notify((count) => count + 1);
		},
	};
}
