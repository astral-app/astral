// CSS animates an indicator only once it is settled, so a page load (or a restored choice) shows the
// pill already in place instead of sliding in from the corner.

/**
 * A sliding indicator's ref: marks it `data-settled` two frames after mount, once it has been placed.
 * @param element The indicator.
 */
export function settleRef(element: HTMLElement): void {
	requestAnimationFrame(() =>
		requestAnimationFrame(() => element.toggleAttribute('data-settled', true)),
	);
}
