import { expect, mock, test } from 'bun:test';

const tools = new Map<string, (input: unknown) => unknown>();

mock.module('~/studio/engine/engine', () => ({
	engine: { tool: (name: string, input: unknown) => tools.get(name)?.(input) },
	onEngineReplaced: () => () => undefined,
}));

const { LETTERS, PAD, drawingIn, emptyDrawing, handwritingFonts, isDrawn, nextMissing, unitsAt } =
	await import('~/studio/builders/handwriting');
const { emptyFontPack } = await import('~/studio/builders/font-pack');
const { packedFile } = await import('~/studio/builders/icon-pack');

function drawn(...letters: string[]) {
	return {
		...emptyDrawing(),
		letters: Object.fromEntries(letters.map((letter) => [letter, [[0, 0, 0, 500]]])),
	};
}

test('the letters asked for are seventy different ones', () => {
	expect(LETTERS).toHaveLength(70);
	expect(new Set(LETTERS).size).toBe(70);
});

test('the next missing letter is looked for from here on, then from the start', () => {
	expect(nextMissing(drawn('b'), 'a')).toBe('c');
	expect(nextMissing(drawn(...LETTERS.slice(1)), 'm')).toBe('a');
	expect(nextMissing(drawn(...LETTERS), 'a')).toBeUndefined();
});

test('a letter without a line counts as skipped', () => {
	const drawing = { ...emptyDrawing(), letters: { a: [] } };

	expect(isDrawn(drawing, 'a')).toBe(false);
	expect(isDrawn(drawn('a'), 'a')).toBe(true);
});

test('the pad covers the height of a letter and nothing outside it', () => {
	expect(unitsAt(0, 0)).toEqual([0, PAD.top]);
	expect(unitsAt(1, 1)).toEqual([PAD.width, PAD.bottom]);
	expect(unitsAt(-1, 3)).toEqual([0, PAD.bottom]);
});

test('each weight becomes a file of its own', () => {
	tools.set('handwriting_fonts', () => [
		{ face: 'normal', file: 'AQI=' },
		{ face: 'bold', file: 'Aw==' },
	]);
	const fonts = handwritingFonts('My Hand', drawn('a'));

	expect([...fonts].map(([face, file]) => [face, file.name, [...file.bytes]])).toEqual([
		['normal', 'normal.ttf', [1, 2]],
		['bold', 'bold.ttf', [3]],
	]);
});

test('only a font made here gives its drawing back', () => {
	const pack = emptyFontPack();

	expect(drawingIn(pack)).toBeUndefined();

	pack.faces.normal = {
		name: '',
		file: { ...packedFile('normal.ttf', new Uint8Array([1])), name: 'normal.ttf' },
	};
	tools.set('handwriting_read', () => null);
	expect(drawingIn(pack)).toBeUndefined();
	tools.set('handwriting_read', () => drawn('a'));
	expect(drawingIn(pack)).toEqual(drawn('a'));
});
