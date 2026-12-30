import type { PhoenixNode } from '~/studio/engine/preview';

const drawn = new WeakMap<Element, PhoenixNode>();
let changes = 0;

/**
 * Remembers which Phoenix node an element draws.
 * @param element The drawn element.
 * @param node The node.
 */
export function rememberNode(element: Element, node: PhoenixNode) {
	if (drawn.get(element) === node) {
		return;
	}

	drawn.set(element, node);
	changes += 1;
}

/**
 * Counts the times an element began to draw another node, so what was found among them can be kept until then.
 * @returns The count.
 */
export function nodeChanges(): number {
	return changes;
}

/**
 * Finds the Phoenix node an element draws.
 * @param element The element.
 * @returns The node, or undefined when the element draws none.
 */
export function nodeOf(element: Element): PhoenixNode | undefined {
	return drawn.get(element);
}
