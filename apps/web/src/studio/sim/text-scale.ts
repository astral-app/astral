import { createSignal } from 'solid-js';

import type { PhoenixNode } from '~/studio/engine/preview';

export const TEXT_SIZES = [
	{ scale: 0.82, label: 'Extra small' },
	{ scale: 1, label: 'Default' },
	{ scale: 1.18, label: 'Extra large' },
	{ scale: 1.35, label: 'Largest' },
	{ scale: 2, label: 'Accessibility 3' },
	{ scale: 3.1, label: 'Accessibility 5' },
] as const;

const SCALED_PROPS = ['fontSize', 'lineHeight'] as const;

const [textScale, setTextScale] = createSignal(1);

export {
	/** How much larger the phone draws text, as the system text size setting does. */
	textScale,
	/** Sets the phone's text size. */
	setTextScale,
};

/**
 * A tree with every text size and line height scaled, as the phone's text size setting scales them.
 * @param node The tree.
 * @param scale The text size, 1 for the default.
 * @returns The scaled tree, the same tree at the default size.
 */
export function withTextScale(node: PhoenixNode, scale: number): PhoenixNode {
	if (scale === 1) {
		return node;
	}

	const props = { ...node.props };

	for (const name of SCALED_PROPS) {
		const value = props[name];

		if (typeof value === 'number') {
			props[name] = Math.round(value * scale * 100) / 100;
		}
	}

	return { ...node, props, children: node.children.map((child) => withTextScale(child, scale)) };
}
