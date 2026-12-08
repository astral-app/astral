import { stringifyToml } from "../engine/tools.ts";
import type { ZipFile } from "../export.ts";
import { slug } from "../theme.ts";
import type { PackedFile } from "./icon-pack.ts";

export const FONT_FACES = [
	{ face: "normal", label: "Regular", weight: 400 },
	{ face: "medium", label: "Medium", weight: 500 },
	{ face: "semibold", label: "Semibold", weight: 600 },
	{ face: "bold", label: "Bold", weight: 700 },
	{ face: "extrabold", label: "Extra bold", weight: 800 },
] as const;

export type FaceName = (typeof FONT_FACES)[number]["face"];
export type FontFile = PackedFile & { name: string };
export type Face = { name: string; file: FontFile | null };
export type FontPack = { name: string; version: string; description: string; faces: Record<FaceName, Face> };

export const SYSTEM_FONTS = [
	"AvenirNext-Regular",
	"AvenirNext-Medium",
	"AvenirNext-DemiBold",
	"AvenirNext-Bold",
	"AvenirNext-Heavy",
	"HelveticaNeue",
	"HelveticaNeue-Medium",
	"HelveticaNeue-Bold",
	"Futura-Medium",
	"Futura-Bold",
	"Georgia",
	"Georgia-Bold",
	"Menlo-Regular",
	"Menlo-Bold",
	"Optima-Regular",
	"Optima-Bold",
	"GillSans",
	"GillSans-SemiBold",
	"GillSans-Bold",
	"Rockwell-Regular",
	"Rockwell-Bold",
	"Didot",
	"Didot-Bold",
	"ChalkboardSE-Regular",
	"ChalkboardSE-Bold",
	"AmericanTypewriter",
	"AmericanTypewriter-Bold",
];

export const PREVIEW_FAMILY = "astral-font-pack";

export function emptyFontPack(): FontPack {
	const faces = Object.fromEntries(FONT_FACES.map(({ face }) => [face, { name: "", file: null }])) as Record<FaceName, Face>;
	return { name: "My Font", version: "0.0.1", description: "Made in the astral playground.", faces };
}

function faceValue(face: Face): string {
	return face.file ? face.file.name : face.name;
}

function fontPackManifest(pack: FontPack): string {
	const faces = Object.fromEntries(FONT_FACES.map(({ face }) => [face, faceValue(pack.faces[face])]).filter(([, value]) => value));
	return stringifyToml({ id: slug(pack.name, "my-font"), name: pack.name, description: pack.description, version: pack.version, faces, authors: [{ name: "you", id: "0" }] });
}

export function fontPackFiles(pack: FontPack): ZipFile[] {
	const id = slug(pack.name, "my-font");
	const files = FONT_FACES.map(({ face }) => pack.faces[face].file).filter((file): file is FontFile => Boolean(file));
	const unique = [...new Map(files.map((file) => [file.name, file])).values()];
	return [{ name: `${id}/manifest.toml`, text: fontPackManifest(pack) }, ...unique.map((file) => ({ name: `${id}/fonts/${file.name}`, bytes: file.bytes }))];
}

function faceSource(face: Face): string | undefined {
	if (face.file) return `url(${JSON.stringify(face.file.url)})`;
	if (face.name) return `local(${JSON.stringify(face.name)})`;
	return undefined;
}

export function fontFaceRules(pack: FontPack): string {
	return FONT_FACES.map(({ face, weight }) => {
		const source = faceSource(pack.faces[face]);
		return source ? `@font-face { font-family: "${PREVIEW_FAMILY}"; font-weight: ${weight}; src: ${source}; }` : "";
	})
		.filter(Boolean)
		.join("\n");
}
