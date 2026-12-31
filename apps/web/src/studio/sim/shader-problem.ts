import { createSignal } from 'solid-js';

const [shaderProblem, setShaderProblem] = createSignal('', { ownedWrite: true });

const [shaderMoment, setShaderMoment] = createSignal<{ seconds: number } | undefined>(undefined);

export {
	/** The second the shader on the phone was asked to go to. */
	shaderMoment,
	/** Has the shader on the phone go on from a second. */
	setShaderMoment,
	/** Why the shader on the phone does not draw, or an empty string. */
	shaderProblem,
	/** Says why the shader does not draw; an empty string says it does. */
	setShaderProblem,
};
