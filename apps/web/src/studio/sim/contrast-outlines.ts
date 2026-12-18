import { createSignal } from 'solid-js';

const [contrastNodes, setContrastNodes] = createSignal<ReadonlySet<number>>(new Set<number>());

export {
	/** The nodes on the shown screen whose text fails WCAG contrast, outlined on the phone. */
	contrastNodes,
	/** Sets the outlined nodes; an empty set clears them. */
	setContrastNodes,
};
