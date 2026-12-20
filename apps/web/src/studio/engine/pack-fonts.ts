import type { PackFace } from '~/studio/builders/font-pack';

let added: FontFace[] = [];

/**
 * Whether a global scope has a font set, as windows and workers do.
 * @param scope The global scope.
 * @returns True when it has `fonts`.
 */
export function hasFonts(
	scope: typeof globalThis,
): scope is typeof globalThis & { fonts: FontFaceSet } {
	return 'fonts' in scope;
}

/**
 * Registers a font pack's faces where this thread's canvases measure text, replacing the previous pack's.
 * @param fonts The thread's font set: `document.fonts` or a worker's `self.fonts`.
 * @param family The family the faces are drawn under.
 * @param faces The pack's faces, empty to remove them.
 * @returns Once every face has loaded or failed.
 */
export async function usePackFaces(
	fonts: FontFaceSet,
	family: string,
	faces: PackFace[],
): Promise<void> {
	for (const font of added) {
		fonts.delete(font);
	}

	added = faces.map(
		({ weight, source }) => new FontFace(family, source, { weight: String(weight) }),
	);

	for (const font of added) {
		fonts.add(font);
	}

	await Promise.allSettled(added.map((font) => font.load()));
}
