import type { ZipFile } from '~/studio/export';

import { shaderCode, shaderFileIn } from './shader';
import { ShaderChecker } from './shader-checker';

let opened: Promise<ShaderChecker> | undefined;
let last: { code: string; problem: string } | undefined;

async function openChecker(): Promise<ShaderChecker> {
	const { default: url } = await import('../../../../../target/studio/shader-check.wasm?url');
	const response = await fetch(url);

	if (!response.ok) {
		throw new Error(`it answered ${response.status}`);
	}

	return new ShaderChecker(await WebAssembly.compile(await response.arrayBuffer()));
}

/**
 * Checks a shader with the compiler phones use, which refuses some code browsers draw. It loads with the first shader.
 * @param code The shader's `paint` function, framed or not.
 * @returns Why no phone would draw it, or an empty string, also while the compiler can't be loaded.
 */
export async function phoneShaderProblem(code: string): Promise<string> {
	try {
		opened ??= openChecker();

		const checker = await opened;

		if (last?.code !== code) {
			last = { code, problem: checker.problem(code) };
		}

		return last.problem;
	} catch (error) {
		opened = undefined;
		console.warn('Failed to load the shader check:', error);

		return '';
	}
}

/**
 * Checks the shader among an addon's files.
 * @param files The addon's files.
 * @returns Why the addon must not leave the studio, or undefined when it may or holds no shader.
 */
export async function shaderRefusal(files: ZipFile[]): Promise<string | undefined> {
	const file = shaderFileIn(files);
	const problem = file && (await phoneShaderProblem(shaderCode(file)));

	return problem ? `Phones can't draw this shader: ${problem}` : undefined;
}
