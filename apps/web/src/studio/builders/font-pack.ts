import { parseToml, stringifyToml } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { AddonFile } from '~/studio/workspace/addon-files';

import { packedFile, type PackedFile } from './icon-pack';

/** The faces a font pack can bring, in the groups the builder shows them in. */
export const FONT_FACES = [
	{ face: 'normal', label: 'Regular', weight: 400, group: 'text', italic: false },
	{ face: 'medium', label: 'Medium', weight: 500, group: 'text', italic: false },
	{ face: 'semibold', label: 'Semibold', weight: 600, group: 'text', italic: false },
	{ face: 'bold', label: 'Bold', weight: 700, group: 'text', italic: false },
	{ face: 'extrabold', label: 'Extra bold', weight: 800, group: 'text', italic: false },
	{ face: 'normal_italic', label: 'Italic', weight: 400, group: 'italic', italic: true },
	{ face: 'medium_italic', label: 'Medium italic', weight: 500, group: 'italic', italic: true },
	{
		face: 'semibold_italic',
		label: 'Semibold italic',
		weight: 600,
		group: 'italic',
		italic: true,
	},
	{ face: 'bold_italic', label: 'Bold italic', weight: 700, group: 'italic', italic: true },
	{
		face: 'extrabold_italic',
		label: 'Extra bold italic',
		weight: 800,
		group: 'italic',
		italic: true,
	},
	{ face: 'code', label: 'Code', weight: 400, group: 'code', italic: false },
	{ face: 'code_semibold', label: 'Code semibold', weight: 600, group: 'code', italic: false },
	{ face: 'code_bold', label: 'Code bold', weight: 700, group: 'code', italic: false },
	{ face: 'heading', label: 'Heading', weight: 800, group: 'heading', italic: false },
	{
		face: 'heading_italic',
		label: 'Heading italic',
		weight: 800,
		group: 'heading',
		italic: true,
	},
] as const;

/** The builder's sections, in order. */
export const FACE_GROUPS = [
	{
		group: 'text',
		title: 'Faces',
		help: "Name an iOS font or upload a .ttf or .otf. Empty weights keep Discord's.",
	},
	{
		group: 'italic',
		title: 'Italics',
		help: 'Real italics for leaning text. Without them it uses the upright faces.',
	},
	{
		group: 'code',
		title: 'Code',
		help: 'For code blocks and inline code. Pick a font whose letters are all equally wide.',
	},
	{
		group: 'heading',
		title: 'Headings',
		help: "For Discord's big display titles.",
	},
] as const;

export type FaceName = (typeof FONT_FACES)[number]['face'];
export type FaceGroup = (typeof FONT_FACES)[number]['group'];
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
	'AvenirNext-Italic',
	'AvenirNext-BoldItalic',
	'HelveticaNeue',
	'HelveticaNeue-Medium',
	'HelveticaNeue-Bold',
	'Futura-Medium',
	'Futura-Bold',
	'Georgia',
	'Georgia-Bold',
	'Menlo-Regular',
	'Menlo-Bold',
	'CourierNewPSMT',
	'CourierNewPS-BoldMT',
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
 * The font family one group of faces is previewed under, apart from the others so code never draws in the text font.
 * @param group The group.
 * @returns The CSS family name.
 */
export function previewFamily(group: FaceGroup): string {
	return group === 'code' || group === 'heading' ? `${PREVIEW_FAMILY}-${group}` : PREVIEW_FAMILY;
}

/**
 * A font pack that replaces no face.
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
 * The name an uploaded font gets in the pack, after the face it draws.
 * @param face The face.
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

export type PackFace = { family: string; weight: number; italic: boolean; source: string };

/**
 * Each face the pack replaces, with the CSS source of its font.
 * @param pack The font pack.
 * @returns The set faces, empty when the pack replaces none.
 */
export function packFaces(pack: FontPack): PackFace[] {
	return FONT_FACES.flatMap(({ face, weight, group, italic }) => {
		const source = faceSource(pack.faces[face]);

		return source ? [{ family: previewFamily(group), weight, italic, source }] : [];
	});
}

/**
 * The @font-face rules that preview the pack on the phone.
 * @param pack The font pack.
 * @returns CSS text, empty when no face is set.
 */
export function fontFaceRules(pack: FontPack): string {
	return packFaces(pack)
		.map(
			({ family, weight, italic, source }) =>
				`@font-face { font-family: "${family}"; font-weight: ${weight}; font-style: ${italic ? 'italic' : 'normal'}; src: ${source}; }`,
		)
		.join('\n');
}
