import { restyledIcons } from '~/studio/engine/checker';
import type { Recipe } from '~/studio/engine/rust/icon-recipe-recipe.gen';
import { ICON_NAMES } from '~/studio/icon-names';
import { discordIcon, setRestyledIcons } from '~/studio/sim/icons';
import { fromBase64, toBase64 } from '~/studio/workspace/base64';

/** Recipes to start from. */
export const STARTING_RECIPES: { label: string; recipe: Recipe }[] = [
	{
		label: 'Glow',
		recipe: {
			fill: { from: '#8B5CF6', to: '#EC4899', angle: 90 },
			shadow: { color: '#80000000', x: 0, y: 1, blur: 1.5 },
		},
	},
	{
		label: 'Two-tone',
		recipe: { fill: { from: '#F8FAFC' }, inside: { color: '#8B5CF6' } },
	},
	{
		label: 'Pixels',
		recipe: { fill: { from: '#34D399', to: '#22D3EE', angle: 0 }, pixels: 20 },
	},
];

/** How many icons go to the worker at once, so the first ones show soon and a new recipe waits for few. */
const AT_ONCE = 40;

const originals = new Map<string, Promise<string | undefined>>();

async function readOriginal(name: string): Promise<string | undefined> {
	const url = discordIcon(name);

	if (!url) {
		return undefined;
	}

	const response = await fetch(url);

	return response.ok ? toBase64(new Uint8Array(await response.arrayBuffer())) : undefined;
}

function original(name: string): Promise<string | undefined> {
	const known = originals.get(name);

	if (known) {
		return known;
	}

	const read = readOriginal(name).catch(() => {
		originals.delete(name);

		return undefined;
	});

	originals.set(name, read);

	return read;
}

async function filesOf(names: string[]): Promise<Record<string, string>> {
	const files = await Promise.all(
		names.map(async (name) => [name, await original(name)] as const),
	);

	return Object.fromEntries(
		files.filter((entry): entry is [string, string] => Boolean(entry[1])),
	);
}

function urlOf(file: string): string {
	return URL.createObjectURL(new Blob([fromBase64(file)], { type: 'image/png' }));
}

async function restyle(
	recipe: Recipe,
	names: readonly string[],
	isWanted: () => boolean,
	show: (icons: Map<string, string>) => void,
): Promise<void> {
	for (let at = 0; at < names.length && isWanted(); at += AT_ONCE) {
		const icons = await filesOf(names.slice(at, at + AT_ONCE));
		const files = await restyledIcons({ recipe, icons });

		if (isWanted()) {
			show(new Map(Object.entries(files).map(([name, file]) => [name, urlOf(file)])));
		}
	}
}

let turn = 0;
let shown = new Map<string, string>();

function keep(icons: Map<string, string>) {
	const next = new Map(shown);

	for (const [name, url] of icons) {
		URL.revokeObjectURL(next.get(name) ?? '');
		next.set(name, url);
	}

	shown = next;
	setRestyledIcons(next);
}

function forgetAll() {
	for (const url of shown.values()) {
		URL.revokeObjectURL(url);
	}

	shown = new Map();
	setRestyledIcons(shown);
}

/**
 * Shows Discord's icons by a recipe wherever the studio draws them. The last pictures stay until new ones are done.
 * @param recipe The open pack's recipe, or null for Discord's own icons.
 * @returns Once every icon shows, or another recipe took over.
 */
export async function wearRecipe(recipe: Recipe | null): Promise<void> {
	turn += 1;

	const mine = turn;

	if (!recipe) {
		forgetAll();

		return;
	}

	try {
		await restyle(recipe, ICON_NAMES, () => mine === turn, keep);
	} catch (error) {
		console.warn("Failed to restyle Discord's icons:", error);
	}
}
