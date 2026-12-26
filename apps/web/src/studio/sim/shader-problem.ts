import { createSignal } from 'solid-js';

const [shaderProblem, setShaderProblem] = createSignal('', { ownedWrite: true });

export {
	/** Why the shader on the phone does not draw, or an empty string. */
	shaderProblem,
	/** Says why the shader does not draw; an empty string says it does. */
	setShaderProblem,
};
