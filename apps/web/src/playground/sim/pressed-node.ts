import { createSignal } from 'solid-js';

import type { PhoenixNode } from '~/playground/engine/preview';

const PRESSED_OPACITY = 0.2;

type Numbered = PhoenixNode & { id?: number };

/** The icon button a finger is on, by its node id, which the painter draws faded as the phone does. */
export const [fadedNode, setFadedNode] = createSignal<number | null>(null);

/**
 * A tree with one node faded as a pressed icon button is.
 * @param node The tree.
 * @param id The pressed node's id.
 * @returns The same tree where the node is not in it.
 */
export function withFaded(node: PhoenixNode, id: number): PhoenixNode {
	if ((node as Numbered).id === id) {
		const opacity = typeof node.props.opacity === 'number' ? node.props.opacity : 1;

		return { ...node, props: { ...node.props, opacity: opacity * PRESSED_OPACITY } };
	}

	const children = node.children.map((child) => withFaded(child, id));
	const changed = children.some((child, index) => child !== node.children[index]);

	return changed ? { ...node, children } : node;
}
