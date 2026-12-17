import { createSignal } from 'solid-js';

const [inspecting, setInspecting] = createSignal(false);

export {
	/** Whether a click on the phone explains what is there instead of pressing it. */
	inspecting,
	/** Turns explaining on or off. */
	setInspecting,
};
