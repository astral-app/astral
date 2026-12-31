import { createSignal } from 'solid-js';

const ASKED = '(prefers-reduced-motion: reduce)';

/**
 * Whether the computer asks for less motion, which the phone starts with.
 * @returns Whether it does.
 */
export function computerWantsLessMotion(): boolean {
	return typeof matchMedia === 'function' && matchMedia(ASKED).matches;
}

const [lessMotion, setLessMotion] = createSignal(computerWantsLessMotion());

export {
	/** Whether the simulated phone asks for less motion, as with Reduce Motion on. */
	lessMotion,
	/** Sets whether the simulated phone asks for less motion. */
	setLessMotion,
};
