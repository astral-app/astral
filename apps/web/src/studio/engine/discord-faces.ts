/** The font files the engine measures with, by weight and then `-italic` for the slanted ones. */
export type Faces = Record<string, Uint8Array>;

const WEIGHTS = { 400: 'Normal', 500: 'Medium', 600: 'Semibold', 700: 'Bold', 800: 'ExtraBold' };

/**
 * Names a font the way `Faces` does.
 * @param weight Its weight, from 400 to 800.
 * @param italic Whether it is slanted.
 * @returns The name.
 */
export function faceName(weight: number | string, italic: boolean): string {
	return italic ? `${weight}-italic` : `${weight}`;
}

/**
 * Loads every font of Discord's text.
 * @param read Reads one file of `public/discord-fonts`; nothing when it is missing.
 * @returns The fonts that loaded. Text in any other is measured on a canvas.
 */
export async function loadFaces(
	read: (file: string) => Promise<Uint8Array | undefined>,
): Promise<Faces> {
	const loaded = await Promise.all(
		Object.entries(WEIGHTS).flatMap(([weight, name]) =>
			[false, true].map(async (italic) => [
				faceName(weight, italic),
				await read(`ggsans-${name}${italic ? 'Italic' : ''}.woff2`),
			]),
		),
	);

	return Object.fromEntries(loaded.filter(([, bytes]) => bytes !== undefined)) as Faces;
}

async function fetched(file: string): Promise<Uint8Array | undefined> {
	try {
		const response = await fetch(new URL(`/discord-fonts/${file}`, self.location.origin));

		return response.ok ? new Uint8Array(await response.arrayBuffer()) : undefined;
	} catch (error) {
		console.warn(`Failed to load the font ${file}:`, error);

		return undefined;
	}
}

let onThisThread: Promise<Faces> | undefined;

/**
 * Loads the fonts the page's own text uses, once for each thread. The browser answers from its cache.
 * @returns The fonts.
 */
export function pageFaces(): Promise<Faces> {
	onThisThread ??= loadFaces(fetched);

	return onThisThread;
}
