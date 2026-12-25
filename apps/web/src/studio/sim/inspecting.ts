import { createSignal } from 'solid-js';

const [inspecting, setInspecting] = createSignal(false);
const [arranging, setArranging] = createSignal(false);
const [restyling, setRestyling] = createSignal(false, { ownedWrite: true });
const [pickingColours, setPickingColours] = createSignal(false);

export {
	/** Whether a click on the phone explains what is there instead of pressing it. */
	inspecting,
	/** Turns explaining on or off. */
	setInspecting,
	/** Whether dragging an element on the phone moves it in the addon's code. */
	arranging,
	/** Turns arranging on or off. */
	setArranging,
	/** Whether a tap on the phone picks an element for the theme to restyle. */
	restyling,
	/** Turns picking an element to restyle on or off. */
	setRestyling,
	/** Whether a right-click on the phone lists the colours there, which needs every node pointable. */
	pickingColours,
	/** Turns colour picking on or off. */
	setPickingColours,
};
