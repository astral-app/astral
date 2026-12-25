import { parseToml, stringifyToml } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { AddonFile } from '~/studio/workspace/addon-files';

import { packedFile, type PackedFile } from './icon-pack';

/** The weights a font pack can replace. */
export const FONT_FACES = [
	{ face: 'normal', label: 'Regular', weight: 400 },
	{ face: 'medium', label: 'Medium', weight: 500 },
	{ face: 'semibold', label: 'Semibold', weight: 600 },
	{ face: 'bold', label: 'Bold', weight: 700 },
	{ face: 'extrabold', label: 'Extra bold', weight: 800 },
] as const;

export type FaceName = (typeof FONT_FACES)[number]['face'];
export type FontFile = PackedFile & { name: string };
export type Face = { name: string; file: FontFile | null };
export type FontPack = {
	name: string;
	version: string;
	description: string;
	faces: Record<FaceName, Face>;
};

type FontPackToml = Partial<Pick<FontPack, 'name' | 'version' | 'description'>> & {
	faces?: Partial<Record<FaceName, string>>;
};

/** PostScript names of fonts iOS ships, offered as suggestions. */
export const SYSTEM_FONTS = [
	'AvenirNext-Regular',
	'AvenirNext-Medium',
	'AvenirNext-DemiBold',
	'AvenirNext-Bold',
	'AvenirNext-Heavy',
	'HelveticaNeue',
	'HelveticaNeue-Medium',
	'HelveticaNeue-Bold',
	'Futura-Medium',
	'Futura-Bold',
	'Georgia',
	'Georgia-Bold',
	'Menlo-Regular',
	'Menlo-Bold',
	'Optima-Regular',
	'Optima-Bold',
	'GillSans',
	'GillSans-SemiBold',
	'GillSans-Bold',
	'Rockwell-Regular',
	'Rockwell-Bold',
	'Didot',
	'Didot-Bold',
	'ChalkboardSE-Regular',
	'ChalkboardSE-Bold',
	'AmericanTypewriter',
	'AmericanTypewriter-Bold',
];

/** The font family the phone previews the pack's faces under. */
export const PREVIEW_FAMILY = 'astral-font-pack';

/**
 * A font pack that replaces no weight.
 * @returns A fresh default pack.
 */
export function emptyFontPack(): FontPack {
	const faces = Object.fromEntries(
		FONT_FACES.map(({ face }) => [face, { name: '', file: null }]),
	) as Record<FaceName, Face>;

	return {
		name: 'My Font',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		faces,
	};
}

/**
 * Reads a font pack back from its manifest and fonts.
 * @param source The manifest.
 * @param files The fonts, by their path in the pack.
 * @returns The pack.
 */
export function fontPackFrom(source: string, files: AddonFile[]): FontPack {
	const table = parseToml<FontPackToml>(source);
	const pack = emptyFontPack();

	pack.name = table.name ?? pack.name;
	pack.version = table.version ?? pack.version;
	pack.description = table.description ?? pack.description;

	for (const { face } of FONT_FACES) {
		const value = table.faces?.[face] ?? '';
		const name = value.split('/').at(-1) ?? '';
		const file = files.find((entry) => entry.name === `fonts/${name}`);

		pack.faces[face] = file
			? { name: '', file: { ...packedFile(name, file.bytes), name } }
			: { name: value, file: null };
	}

	return pack;
}

function extensionOf(name: string): string {
	return /\.otf$/i.test(name) ? 'otf' : 'ttf';
}

/**
 * The name an uploaded font gets in the pack, after the weight it draws.
 * @param face The weight.
 * @param upload The picked file's name.
 * @returns The file name.
 */
export function fontFileName(face: FaceName, upload: string): string {
	return `${face}.${extensionOf(upload)}`;
}

function freeFontName(face: FaceName, wanted: string, taken: Map<string, FontFile>): string {
	const names = [wanted, fontFileName(face, wanted)];
	let count = 2;

	while (names.every((name) => taken.has(name))) {
		names.push(`${face}-${count}.${extensionOf(wanted)}`);
		count += 1;
	}

	return names.find((name) => !taken.has(name)) ?? wanted;
}

type NamedFonts = { files: Map<string, FontFile>; names: Partial<Record<FaceName, string>> };

function namedFonts(pack: FontPack): NamedFonts {
	const files = new Map<string, FontFile>();
	const names: Partial<Record<FaceName, string>> = {};

	for (const { face } of FONT_FACES) {
		const file = pack.faces[face].file;

		if (file) {
			const shared = [...files].find(([, kept]) => kept.bytes === file.bytes)?.[0];
			const name = shared ?? freeFontName(face, file.name, files);

			files.set(name, file);
			names[face] = name;
		}
	}

	return { files, names };
}

function fontPackManifest(pack: FontPack, names: NamedFonts['names']): string {
	const faces = Object.fromEntries(
		FONT_FACES.map(({ face }) => [face, names[face] ?? pack.faces[face].name]).filter(
			([, value]) => value,
		),
	);

	return stringifyToml({
		id: slug(pack.name, 'my-font'),
		name: pack.name,
		description: pack.description,
		version: pack.version,
		faces,
		authors: [{ name: 'you', id: '0' }],
	});
}

/**
 * The files of the font pack's zip: its manifest and each uploaded font once.
 * @param pack The font pack.
 * @returns The zip entries.
 */
export function fontPackFiles(pack: FontPack): ZipFile[] {
	const id = slug(pack.name, 'my-font');
	const { files, names } = namedFonts(pack);

	return [
		{ name: `${id}/manifest.toml`, text: fontPackManifest(pack, names) },
		...[...files].map(([name, { bytes }]) => ({ name: `${id}/fonts/${name}`, bytes })),
	];
}

function faceSource(face: Face): string | undefined {
	if (face.file) {
		return `url(${JSON.stringify(face.file.url)})`;
	}

	if (face.name) {
		return `local(${JSON.stringify(face.name)})`;
	}

	return undefined;
}

export type PackFace = { weight: number; source: string };

/**
 * Each weight the pack replaces, with the CSS source of its face.
 * @param pack The font pack.
 * @returns The set weights, empty when the pack replaces none.
 */
export function packFaces(pack: FontPack): PackFace[] {
	return FONT_FACES.flatMap(({ face, weight }) => {
		const source = faceSource(pack.faces[face]);

		return source ? [{ weight, source }] : [];
	});
}

/**
 * The @font-face rules that preview the pack on the phone.
 * @param pack The font pack.
 * @returns CSS text, empty when no weight is set.
 */
export function fontFaceRules(pack: FontPack): string {
	return packFaces(pack)
		.map(
			({ weight, source }) =>
				`@font-face { font-family: "${PREVIEW_FAMILY}"; font-weight: ${weight}; src: ${source}; }`,
		)
		.join('\n');
}
