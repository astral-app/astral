import { createSignal } from 'solid-js';

const [pickingObject, setPickingObject] = createSignal(false, { ownedWrite: true });
const [pickedNodes, setPickedNodes] = createSignal<readonly number[]>([], {
	ownedWrite: true,
});
const [objectsOpen, setObjectsOpen] = createSignal(false, { ownedWrite: true });

export {
	/** Whether a tap on the phone opens the data behind what is there instead of pressing it. */
	pickingObject,
	/** Turns picking data on or off. */
	setPickingObject,
	/** Every node under the last tap that picked data, from the front to the back. */
	pickedNodes,
	/** Sets what was tapped while picking data. */
	setPickedNodes,
	/** Whether data is shown next to the phone, which needs every node outlinable. */
	objectsOpen,
	/** Says whether data is shown next to the phone. */
	setObjectsOpen,
};
