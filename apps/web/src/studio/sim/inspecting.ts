import { createSignal } from 'solid-js';

const [inspecting, setInspecting] = createSignal(false);
const [pickingColours, setPickingColours] = createSignal(false);

export {
	/** Whether a click on the phone explains what is there instead of pressing it. */
	inspecting,
	/** Turns explaining on or off. */
	setInspecting,
	/** Whether a right-click on the phone lists the colours there, which needs every node pointable. */
	pickingColours,
	/** Turns colour picking on or off. */
	setPickingColours,
};
