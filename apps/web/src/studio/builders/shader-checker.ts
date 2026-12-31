type Exports = {
	memory: WebAssembly.Memory;
	shader_alloc: (size: number) => number;
	shader_check: (pointer: number, size: number) => number;
	shader_problem_length: () => number;
};

const TOO_COMPLEX = 'the shader is too complex to check';
const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** The compiler phones draw shaders with, `crates/shader`, as a module for the browser. */
export class ShaderChecker {
	private loaded: Exports | undefined;

	constructor(private readonly module: WebAssembly.Module) {}

	/**
	 * Translates a shader for Metal, OpenGL ES and Vulkan, as phones do.
	 * @param code Its `paint` function.
	 * @returns Why a phone would not draw it, starting with its line where there is one, or an empty string.
	 */
	problem(code: string): string {
		try {
			return this.check(code);
		} catch {
			// A trap leaves the module's memory as it was at that moment, so the next check starts over.
			this.loaded = undefined;

			return TOO_COMPLEX;
		}
	}

	private check(code: string): string {
		this.loaded ??= new WebAssembly.Instance(this.module).exports as Exports;

		const { memory, shader_alloc, shader_check, shader_problem_length } = this.loaded;
		const bytes = encoder.encode(code);
		const asked = shader_alloc(bytes.length);

		new Uint8Array(memory.buffer, asked, bytes.length).set(bytes);

		const problem = shader_check(asked, bytes.length);

		return decoder.decode(new Uint8Array(memory.buffer, problem, shader_problem_length()));
	}
}
