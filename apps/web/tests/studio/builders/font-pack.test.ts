import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	parseToml: (text: string) => JSON.parse(text) as object,
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { emptyFontPack, fontFileName, fontPackFiles, fontPackFrom } =
	await import('~/studio/builders/font-pack');
const { packedFile } = await import('~/studio/builders/icon-pack');

function font(name: string, ...bytes: number[]) {
	return { name: '', file: { ...packedFile(name, new Uint8Array(bytes)), name } };
}

function built(pack: ReturnType<typeof emptyFontPack>) {
	const [manifest, ...files] = fontPackFiles(pack);
	const { faces } = JSON.parse(manifest?.text ?? '{}') as { faces: Record<string, string> };

	return {
		faces,
		fonts: files.map((file) => [file.name.split('/').at(-1), [...(file.bytes ?? [])]]),
	};
}

test('two weights uploaded under one file name both reach the pack', () => {
	const pack = emptyFontPack();

	pack.faces.normal = font('font.ttf', 1);
	pack.faces.bold = font('font.ttf', 2);

	expect(built(pack)).toEqual({
		faces: { normal: 'font.ttf', bold: 'bold.ttf' },
		fonts: [
			['font.ttf', [1]],
			['bold.ttf', [2]],
		],
	});
});

test('a weight that shares its file name with a third weight still gets its own', () => {
	const pack = emptyFontPack();

	pack.faces.normal = font('bold.ttf', 1);
	pack.faces.bold = font('bold.ttf', 2);

	expect(built(pack).faces).toEqual({ normal: 'bold.ttf', bold: 'bold-2.ttf' });
});

test('one font used for two weights ships once', () => {
	const source = JSON.stringify({ faces: { normal: 'all.ttf', bold: 'all.ttf' } });
	const files = [{ name: 'fonts/all.ttf', bytes: new Uint8Array([7]) }];

	expect(built(fontPackFrom(source, files))).toEqual({
		faces: { normal: 'all.ttf', bold: 'all.ttf' },
		fonts: [['all.ttf', [7]]],
	});
});

test('an uploaded font is named after its weight', () => {
	expect(fontFileName('semibold', 'My Font.OTF')).toBe('semibold.otf');
	expect(fontFileName('normal', 'font')).toBe('normal.ttf');
});
