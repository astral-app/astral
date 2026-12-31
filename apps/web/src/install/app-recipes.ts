const STORE = 'https://api.astral.llc/v1/recipes';
const encoder = new TextEncoder();

async function stored(name: string): Promise<Uint8Array<ArrayBuffer> | undefined> {
	const answer = await fetch(`${STORE}/${name}`).catch(() => undefined);

	return answer?.ok ? new Uint8Array(await answer.arrayBuffer()) : undefined;
}

async function offer(ipa: string): Promise<Uint8Array | undefined> {
	const [recipe, signature] = await Promise.all([
		stored(`${ipa}-recipe`),
		stored(`${ipa}-recipe.sig`),
	]);

	if (!recipe || !signature) {
		return undefined;
	}

	const head = encoder.encode(`${ipa}\n${new TextDecoder().decode(signature).trim()}\n`);
	const bytes = new Uint8Array(head.length + recipe.length);
	bytes.set(head);
	bytes.set(recipe, head.length);

	return bytes;
}

/**
 * Fetches what the full and the slim app of a release are made of.
 * @param version The version of astral.
 * @returns For each app whose recipe is stored, its name, the signature and the recipe, in the form the check reads.
 */
export async function recipeOffers(version: string): Promise<Uint8Array[]> {
	const offers = await Promise.all(
		[`astral-${version}.ipa`, `astral-${version}-slim.ipa`].map(offer),
	);

	return offers.filter((found) => found !== undefined);
}
