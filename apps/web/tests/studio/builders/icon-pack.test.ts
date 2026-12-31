import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	parseToml: (text: string) => JSON.parse(text) as object,
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { emptyIconPack, iconPackFiles, iconPackFrom } = await import('~/studio/builders/icon-pack');

function manifest(pack: ReturnType<typeof emptyIconPack>): string {
	return iconPackFiles(pack)[0]?.text ?? '';
}

test('a recipe is saved without the parts it leaves out and read back', () => {
	const pack = {
		...emptyIconPack(),
		recipe: { fill: { from: '#FFFFFF', to: null }, pixels: 20, shadow: null },
	};
	const { recipe } = JSON.parse(manifest(pack)) as { recipe: object };

	expect(recipe).toEqual({ fill: { from: '#FFFFFF' }, pixels: 20 });
	expect(iconPackFrom(manifest(pack), []).recipe).toEqual({
		fill: { from: '#FFFFFF' },
		pixels: 20,
	});
});

test('a pack without a recipe says nothing about one', () => {
	expect(manifest(emptyIconPack())).not.toContain('recipe');
	expect(iconPackFrom(manifest(emptyIconPack()), []).recipe).toBeNull();
});
