import { createSignal } from 'solid-js';

import type { PhoenixFrames, PhoenixNode } from '~/studio/engine/preview';

export type ShownLayout = { tree: PhoenixNode; frames: PhoenixFrames };

const [shown, setShown] = createSignal<ShownLayout[]>([]);

/**
 * The layers of the phone's screen as last laid out, bottom first.
 * @returns Each layer's tree and frames.
 */
export function shownLayout(): ShownLayout[] {
	return shown();
}

/**
 * Remembers one layer of the phone's screen once it is laid out.
 * @param index The layer's position, bottom first.
 * @param layout Its tree and frames.
 */
export function rememberLayer(index: number, layout: ShownLayout) {
	setShown((layers) => {
		const next = layers.slice(0, index + 1);
		next[index] = layout;

		return next;
	});
}
