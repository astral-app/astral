import { expect, mock, test } from 'bun:test';

const tables = new Map<string, object>();

await mock.module('~/studio/engine/tools', () => ({
	neededApi: () => '0.1.0',
	parseToml: (text: string) => structuredClone(tables.get(text) ?? {}),
	stringifyToml: (table: object) => {
		const text = JSON.stringify(table);

		tables.set(text, table);

		return text;
	},
}));

const { emptyShader, shaderFiles, shaderFrom, shaderLine, shaderLook } =
	await import('~/studio/builders/shader');
const { addonsIn } = await import('~/studio/workspace/addon-files');

const SHADER = {
	...emptyShader(),
	name: 'Slow Tide',
	colors: ['#112233', '#445566'],
	speed: 0.5,
	opacity: 0.4,
	wakesOnMessages: true,
	code: 'fn paint() {}',
};

test('a shader survives being saved, zipped and opened again', () => {
	const files = shaderFiles(SHADER).map(({ name, text, bytes }) => ({
		name,
		bytes: bytes ?? new TextEncoder().encode(text),
	}));
	const [addon] = addonsIn(files, 'fallback');

	expect(addon).toMatchObject({ kind: 'shader', name: 'Slow Tide' });
	expect(addon.files.map((file) => file.name)).toEqual(['shader.wgsl']);
	expect(shaderFrom(addon.source, addon.files)).toEqual(SHADER);
});

test('the phone gets the code, colours, speed and strength', () => {
	expect(JSON.parse(shaderLook(SHADER))).toEqual({
		source: 'fn paint() {}',
		colors: ['#112233', '#445566'],
		speed: 0.5,
		opacity: 0.4,
		wakes_on_messages: true,
	});
});

test('a problem points at its line', () => {
	expect(shaderLine('line 3: unknown name')).toEqual({ line: 3, message: 'unknown name' });
	expect(shaderLine('no WebGPU')).toEqual({ line: 1, message: 'no WebGPU' });
});
