import { parseToml, stringifyToml } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { AddonFile } from '~/studio/workspace/addon-files';

/** The file a shader addon keeps its code in. */
export const SHADER_FILE = 'shader.wgsl';
export const MOST_COLORS = 4;
export const DEFAULT_OPACITY = 0.6;
export const FASTEST = 3;
export const SLOWEST = 0.2;

export type Shader = {
	name: string;
	version: string;
	description: string;
	/** Its own colours as #RRGGBB; none takes the theme's. */
	colors: string[];
	speed: number;
	opacity: number;
	/** Whether it stands still until a message arrives. */
	wakesOnMessages: boolean;
	code: string;
};

type ShaderToml = Partial<Omit<Shader, 'code' | 'wakesOnMessages'>> & {
	wakes_on_messages?: boolean;
};

const STARTER = `fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    let wave = 0.5 + 0.5 * sin(at.y * 8.0 + sin(at.x * 5.0 + time) + time);
    return vec4f(mix(theme_color(0), theme_color(1), wave), 0.8);
}
`;

/**
 * A shader of slow waves in the theme's colours.
 * @returns A fresh default shader.
 */
export function emptyShader(): Shader {
	return {
		name: 'My Shader',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		colors: [],
		speed: 1,
		opacity: DEFAULT_OPACITY,
		wakesOnMessages: false,
		code: STARTER,
	};
}

/**
 * Reads a shader back from its manifest and code.
 * @param source The manifest.
 * @param files The addon's files, by their path in its folder.
 * @returns The shader.
 */
export function shaderFrom(source: string, files: AddonFile[]): Shader {
	const table = parseToml<ShaderToml>(source);
	const shader = emptyShader();
	const code = files.find((file) => file.name === SHADER_FILE);

	return {
		name: table.name ?? shader.name,
		version: table.version ?? shader.version,
		description: table.description ?? shader.description,
		colors: Array.isArray(table.colors) ? table.colors.map(String).slice(0, MOST_COLORS) : [],
		speed: typeof table.speed === 'number' ? table.speed : shader.speed,
		opacity: typeof table.opacity === 'number' ? table.opacity : shader.opacity,
		wakesOnMessages: table.wakes_on_messages === true,
		code: code ? new TextDecoder().decode(code.bytes) : shader.code,
	};
}

function shaderManifest(shader: Shader): string {
	return stringifyToml({
		id: slug(shader.name, 'my-shader'),
		name: shader.name,
		description: shader.description,
		version: shader.version,
		...(shader.colors.length > 0 ? { colors: [...shader.colors] } : {}),
		speed: shader.speed,
		opacity: shader.opacity,
		...(shader.wakesOnMessages ? { wakes_on_messages: true } : {}),
		authors: [{ name: 'you', id: '0' }],
	});
}

/**
 * The files of the shader's zip: its manifest and its code.
 * @param shader The shader.
 * @returns The zip entries.
 */
export function shaderFiles(shader: Shader): ZipFile[] {
	const id = slug(shader.name, 'my-shader');

	return [
		{ name: `${id}/manifest.toml`, text: shaderManifest(shader) },
		{ name: `${id}/${SHADER_FILE}`, bytes: new TextEncoder().encode(shader.code) },
	];
}

/**
 * What the simulated phone draws a shader from.
 * @param shader The shader.
 * @returns Its code, colours, speed, opacity and whether messages wake it, as JSON.
 */
export function shaderLook({ code, colors, speed, opacity, wakesOnMessages }: Shader): string {
	return JSON.stringify({
		source: code,
		colors,
		speed,
		opacity,
		wakes_on_messages: wakesOnMessages,
	});
}

/**
 * Where a problem the browser reported lies.
 * @param problem The problem, such as `line 3: unknown name`.
 * @returns Its line and what's wrong; line 1 when it names none.
 */
export function shaderLine(problem: string): { line: number; message: string } {
	const [, line, message] = /^line (\d+): (.*)$/s.exec(problem) ?? [];

	return line ? { line: Number(line), message } : { line: 1, message: problem };
}

/**
 * The code of the shader among an addon's files.
 * @param files The files; a bundle keeps its shader in a folder.
 * @returns The shader's file, or undefined when there is none.
 */
export function shaderFileIn(files: ZipFile[]): ZipFile | undefined {
	return files.find(({ name }) => name === SHADER_FILE || name.endsWith(`/${SHADER_FILE}`));
}

/**
 * Reads a shader's file.
 * @param file The file.
 * @returns Its code.
 */
export function shaderCode({ text, bytes }: ZipFile): string {
	return text ?? new TextDecoder().decode(bytes);
}
