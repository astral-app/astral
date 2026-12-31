import { createSignal } from 'solid-js';

const [pickingObject, setPickingObject] = createSignal(false, { ownedWrite: true });
const [pickedNode, setPickedNode] = createSignal<{ node: number } | null>(null);
const [objectsOpen, setObjectsOpen] = createSignal(false, { ownedWrite: true });

export {
	/** Whether a tap on the phone opens the data behind what is there instead of pressing it. */
	pickingObject,
	/** Turns picking data on or off. */
	setPickingObject,
	/** What was last tapped while picking data. */
	pickedNode,
	/** Sets what was tapped while picking data. */
	setPickedNode,
	/** Whether data is shown next to the phone, which needs every node outlinable. */
	objectsOpen,
	/** Says whether data is shown next to the phone. */
	setObjectsOpen,
};
