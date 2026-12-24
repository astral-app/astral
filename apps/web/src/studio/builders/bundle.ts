import { parseToml, stringifyToml } from '~/studio/engine/tools';
import { slug } from '~/studio/export';

import { copiedParts, type BundleParts } from './bundle-parts';

export type Bundle = { name: string; version: string; description: string; parts: BundleParts };

type BundleToml = Partial<Omit<Bundle, 'parts'>>;

/**
 * A bundle with nothing in it.
 * @returns A fresh default bundle.
 */
export function emptyBundle(): Bundle {
	return {
		name: 'My Bundle',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		parts: {},
	};
}

/**
 * Reads a bundle back from its manifest and the parts saved beside it.
 * @param source The manifest.
 * @param parts The parts.
 * @returns The bundle.
 */
export function bundleFrom(source: string, parts: BundleParts = {}): Bundle {
	const table = parseToml<BundleToml>(source);
	const empty = emptyBundle();

	return {
		name: table.name ?? empty.name,
		version: table.version ?? empty.version,
		description: table.description ?? empty.description,
		parts: copiedParts(parts),
	};
}

/**
 * A bundle's own manifest, which never names its parts: astral finds them by their folders.
 * @param bundle The bundle.
 * @returns The TOML.
 */
export function bundleManifest(bundle: Bundle): string {
	return stringifyToml({
		id: slug(bundle.name, 'my-bundle'),
		name: bundle.name,
		description: bundle.description,
		version: bundle.version,
		authors: [{ name: 'you', id: '0' }],
	});
}
