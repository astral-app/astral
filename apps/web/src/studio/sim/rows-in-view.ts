type Edges = Pick<DOMRect, 'top' | 'bottom'>;

function firstWhere(count: number, holds: (index: number) => boolean): number {
	let low = 0;
	let high = count;

	while (low < high) {
		const middle = Math.floor((low + high) / 2);

		if (holds(middle)) {
			high = middle;
		} else {
			low = middle + 1;
		}
	}

	return low;
}

/**
 * Finds the first and last row in view, measuring only a few of them.
 * @param count How many rows there are, from top to bottom.
 * @param edgesOf Measures a row.
 * @param view The edges of what is in view.
 * @returns The two rows' indices, or undefined when no row is in view.
 */
export function rowsInView(
	count: number,
	edgesOf: (index: number) => Edges,
	view: Edges,
): [number, number] | undefined {
	const first = firstWhere(count, (index) => edgesOf(index).bottom > view.top);
	const last = firstWhere(count, (index) => edgesOf(index).top >= view.bottom) - 1;

	return first <= last ? [first, last] : undefined;
}
