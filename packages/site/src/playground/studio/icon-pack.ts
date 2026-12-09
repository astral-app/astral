import { stringifyToml, type TomlTable } from "../engine/tools.ts";
import type { ZipFile } from "../export.ts";
import { slug } from "../theme.ts";

export type PackedFile = { url: string; bytes: Uint8Array<ArrayBuffer> };
export type IconAlias = { name: string; target: string };
export type IconPack = { name: string; version: string; description: string; icons: Record<string, PackedFile>; aliases: IconAlias[] };

export const PREVIEW_ROWS = ["ic_mana_settings", "ic_mana_bell", "ic_mana_lock", "ic_mana_paintbrush_thin", "ic_mana_puzzle_piece", "ic_mana_activities"];

export function emptyIconPack(): IconPack {
	return { name: "My Icons", version: "0.0.1", description: "Made in the astral playground.", icons: {}, aliases: [] };
}

export function iconName(fileName: string): string {
	return fileName.replace(/\.png$/i, "").replace(/@\dx$/, "");
}

export function iconOverrides(pack: IconPack): Map<string, string> {
	const map = new Map(Object.entries(pack.icons).map(([name, entry]) => [name, entry.url]));
	for (const alias of pack.aliases) {
		const target = pack.icons[alias.target];
		if (alias.name && target) map.set(alias.name, target.url);
	}
	return map;
}

function iconPackManifest(pack: IconPack): string {
	const table: TomlTable = { id: slug(pack.name, "my-icons"), name: pack.name, description: pack.description, version: pack.version };
	const aliases = Object.fromEntries(pack.aliases.filter((alias) => alias.name && alias.target).map((alias) => [alias.name, alias.target]));
	if (Object.keys(aliases).length > 0) table.aliases = aliases;
	table.authors = [{ name: "you", id: "0" }];
	return stringifyToml(table);
}

export function iconPackFiles(pack: IconPack): ZipFile[] {
	const id = slug(pack.name, "my-icons");
	return [{ name: `${id}/manifest.toml`, text: iconPackManifest(pack) }, ...Object.entries(pack.icons).map(([name, entry]) => ({ name: `${id}/icons/${name}@3x.png`, bytes: entry.bytes }))];
}

export async function readFile(file: File, type: string): Promise<PackedFile> {
	const bytes = new Uint8Array(await file.arrayBuffer());
	return { url: URL.createObjectURL(new Blob([bytes], { type })), bytes };
}

export function pickFiles(accept: string, multiple: boolean): Promise<File[]> {
	return new Promise((resolve) => {
		const input = document.createElement("input");
		input.type = "file";
		input.accept = accept;
		input.multiple = multiple;
		input.addEventListener("change", () => resolve([...(input.files ?? [])]));
		input.click();
	});
}
