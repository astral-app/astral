import { beforeEach, expect, mock, test } from 'bun:test';

import type { RestyleRequest } from '~/studio/engine/rust/studio-icon-recipe.gen';

const NAMES = Array.from({ length: 90 }, (_, index) => `ic_${index}`);
const asked: RestyleRequest[] = [];
let shown = new Map<string, string>();
let answer = (request: RestyleRequest) => Promise.resolve({ ...request.icons });

mock.module('~/studio/engine/checker', () => ({
	restyledIcons: (request: RestyleRequest) => {
		asked.push(request);

		return answer(request);
	},
}));
mock.module('~/studio/icon-names', () => ({ ICON_NAMES: NAMES }));
mock.module('~/studio/sim/icons', () => ({
	discordIcon: (name: string) => (name === 'ic_1' ? undefined : 'data:image/png;base64,AQ=='),
	setRestyledIcons: (next: Map<string, string>) => {
		shown = next;
	},
}));

const { STARTING_RECIPES, wearRecipe } = await import('~/studio/builders/icon-recipe');
const [glow, twoTone] = STARTING_RECIPES.map(({ recipe }) => recipe);

beforeEach(async () => {
	answer = (request) => Promise.resolve({ ...request.icons });
	await wearRecipe(null);
	asked.length = 0;
});

test('every icon Discord ships is restyled, a few at a time', async () => {
	await wearRecipe(glow);

	expect(asked).toHaveLength(3);
	expect(shown.size).toBe(NAMES.length - 1);
	expect(shown.has('ic_1')).toBe(false);
});

test('a new recipe stops the one before it', async () => {
	const { promise, resolve } = Promise.withResolvers<void>();

	answer = async (request) => {
		await promise;

		return { ...request.icons };
	};

	const first = wearRecipe(glow);

	await Bun.sleep(5);
	answer = (request) => Promise.resolve({ ...request.icons });
	await wearRecipe(twoTone);

	const kept = shown;

	resolve();
	await first;
	expect(shown).toBe(kept);
	expect(asked.filter(({ recipe }) => recipe === glow)).toHaveLength(1);
});

test('no recipe puts every icon of Discord back', async () => {
	await wearRecipe(glow);
	await wearRecipe(null);

	expect(shown.size).toBe(0);
});
