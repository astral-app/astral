import { createSignal } from 'solid-js';

const [outlinedNodes, setOutlinedNodes] = createSignal<ReadonlySet<number>>(new Set<number>(), {
	ownedWrite: true,
});

export {
	/** The nodes on the shown screen a check found something about, outlined on the phone. */
	outlinedNodes,
	/** Sets the outlined nodes; an empty set clears them. */
	setOutlinedNodes,
};
