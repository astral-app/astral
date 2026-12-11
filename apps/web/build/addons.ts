import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
// Builds `virtual:astral-addons` from the signed catalog, each addon's own files and its git history.
// Runs at build time only; the site ships the result as static data.
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import type { Plugin } from 'vite';

import { parseToml } from './site-wasm.ts';

import type { Addon, AddonKind, Author, Change, Release } from '../src/addons/types';

const run = promisify(execFile);
const repo = resolve(import.meta.dirname, '../../..');
const packages = join(repo, 'packages');
const addonsDir = join(packages, 'addons');
const github = 'https://github.com/astral-app/astral';
const virtualId = 'virtual:astral-addons';
const resolvedId = `\0${virtualId}`;
// Just the plugin count, for pages that quote it without loading the whole catalog.
const countId = 'virtual:astral-addons/count';
const publishedCatalog = 'https://astral.llc/catalog/';
const fetchedOnUse = new Set(['emoji', 'animated']);
const resolvedCountId = `\0${countId}`;
const remixId = 'virtual:astral-addons/remix';
const resolvedRemixId = `\0${remixId}`;

// The parts of each TOML file the site reads. Every field is optional where a missing file reads as `{}`.
type Strings = Partial<Record<string, string>>;
type Entry = {
	id: string;
	name: string;
	version: string;
	description: string;
	base: string;
	icon?: string;
	min_api_version?: string;
	authors?: Author[];
};
type CatalogIndex = Partial<Record<string, Entry[]>>;
type Manifest = {
	permissions?: string[];
	authors?: Author[];
	faces?: Record<string, string>;
};
type SettingEntry = { type: string; title?: string; subtitle?: string };
type SettingsSchema = { setting?: SettingEntry[] };
type ThemeFile = {
	colors?: Record<string, string>;
	tint?: { color?: string };
	background?: { gradient?: string[] };
	radius?: { scale?: number };
	font?: { scale?: number };
};
type History = { recent: Release[]; created?: string };

const sections: [string, AddonKind][] = [
	['plugins', 'plugin'],
	['themes', 'theme'],
	['icon-packs', 'icon-pack'],
	['emoji-packs', 'emoji-pack'],
	['font-packs', 'font-pack'],
];

function readToml<T>(path: string): T {
	const table = existsSync(path) ? parseToml(readFileSync(path, 'utf8')) : {};

	return table as T;
}

/** Collects asset paths; the generated module imports each one so Vite fingerprints and copies it. */
class Assets {
	paths: string[] = [];
	add(path: string) {
		const index = this.paths.push(path) - 1;

		return `__ASSET_${index}__`;
	}
}

const permissionText = readToml<Strings>(join(packages, 'core/i18n/en-US.toml'));

function folderOf(kind: AddonKind, entry: Entry): string {
	if (kind !== 'plugin') {
		return join(addonsDir, entry.base);
	}

	// Plugin folders drop the `astral.` prefix the catalog keeps in `base`.
	return join(addonsDir, 'plugins', entry.id.replace(/^astral\./, ''));
}

function pluginLuaFiles(path: string): string[] {
	return readdirSync(path, { recursive: true, encoding: 'utf8' }).filter(
		(name) => name.endsWith('.lua') && !name.startsWith('tests'),
	);
}

function remixSource(kind: AddonKind, path: string): string | undefined {
	if (kind !== 'plugin') {
		return undefined;
	}

	const files = pluginLuaFiles(path);

	return files.length === 1 && files[0] === 'main.lua'
		? readFileSync(join(path, 'main.lua'), 'utf8')
		: undefined;
}

function remixes(): Record<string, { name: string; authors: Author[]; source: string }> {
	const catalog = readToml<CatalogIndex>(join(packages, 'catalog/index.toml'));
	const entries = (catalog.plugins ?? []).flatMap((entry) => {
		const path = folderOf('plugin', entry);
		const source = remixSource('plugin', path);
		const manifest = readToml<Manifest>(join(path, 'manifest.toml'));

		return source
			? [
					[
						entry.id,
						{
							name: entry.name,
							authors: entry.authors ?? manifest.authors ?? [],
							source,
						},
					],
				]
			: [];
	});

	return Object.fromEntries(entries);
}

function shippedSize(path: string): number {
	if (!statSync(path).isDirectory()) {
		return statSync(path).size;
	}

	let total = 0;

	for (const name of readdirSync(path)) {
		if (name === 'tests' || name === 'i18n' || fetchedOnUse.has(name)) {
			continue;
		}

		const child = join(path, name);

		// Plugins ship bytecode; the source beside it only feeds line numbers.
		if (name.endsWith('.lua') && existsSync(`${child}c`)) {
			continue;
		}

		total += shippedSize(child);
	}

	return total;
}

function pluginIcon(entry: Entry, folder: string, assets: Assets) {
	const png = join(packages, 'assets/plugin-icons', `${entry.icon}.png`);

	if (entry.icon && existsSync(png)) {
		return assets.add(png);
	}

	const svg = join(packages, 'assets/readme-icons', `${basename(folder)}.svg`);

	return existsSync(svg) ? assets.add(svg) : undefined;
}

function pluginSettings(folder: string) {
	const schema = readToml<SettingsSchema>(join(folder, 'settings.toml'));
	const strings = readToml<Strings>(join(folder, 'i18n/en-US.toml'));
	const text = (key?: string) => (key ? (strings[key] ?? key) : undefined);

	return (schema.setting ?? [])
		.filter((setting) => setting.type !== 'notice')
		.map((setting) => ({
			type: setting.type,
			title: text(setting.title)!,
			subtitle: text(setting.subtitle),
		}));
}

const argb = (value: string) =>
	`#${value.slice(2)}${value.slice(0, 2) === 'FF' ? '' : value.slice(0, 2)}`;

function themeDetails(path: string) {
	const theme = readToml<ThemeFile>(path);
	const colors = Object.values(theme.colors ?? {});

	return {
		accent: theme.colors?.FF5865F2
			? argb(theme.colors.FF5865F2)
			: (theme.tint?.color ?? '#5865F2'),
		gradient: theme.background?.gradient ?? undefined,
		swatches: [...new Set(colors.filter((color) => color.startsWith('FF')).map(argb))],
		radiusScale: theme.radius?.scale,
		fontScale: theme.font?.scale,
	};
}

function iconPreviews(folder: string, assets: Assets) {
	const icons = readdirSync(join(folder, 'icons'))
		.filter((name) => name.startsWith('ic_mana_'))
		.sort();
	// An even spread over the alphabet reads as the whole pack rather than its first letter.
	const step = Math.max(1, Math.floor(icons.length / 60));

	return {
		count: icons.length,
		icons: icons
			.filter((_, index) => index % step === 0)
			.slice(0, 60)
			.map((name) => ({
				name: name.replace(/^ic_mana_|@3x\.png$/g, '').replaceAll('_', ' '),
				src: assets.add(join(folder, 'icons', name)),
			})),
	};
}

function imagesIn(folder: string): string[] {
	return existsSync(folder) ? readdirSync(folder).sort() : [];
}

function emojiDetails(folder: string, base: string) {
	const still = imagesIn(join(folder, 'emoji'));
	const animated = imagesIn(join(folder, 'animated'));
	const plain = animated.filter((name) => !name.includes('-fe0f') && !/-1f3f[b-f]/.test(name));
	const step = Math.max(1, Math.floor(plain.length / 45));

	return {
		count: still.length,
		animatedCount: animated.length,
		samples: plain
			.filter((_, index) => index % step === 0)
			.slice(0, 45)
			.map((name) => `${publishedCatalog}${base}animated/${name}`),
	};
}

async function git(args: string[]) {
	try {
		const { stdout } = await run('git', args, { cwd: repo, maxBuffer: 64 * 1024 * 1024 });

		return stdout;
	} catch {
		// A shallow or missing clone just means no history.
		return '';
	}
}

function change(subject: string, sha: string): Change {
	const match = /^(\w+)(?:\(([^)]*)\))?!?:\s*(.*)$/.exec(subject);
	const type = match?.[1] ?? '';
	let text = match?.[3] ?? subject;
	const pr = /\s*\(#(\d+)\)$/.exec(text);

	if (pr) {
		text = text.slice(0, pr.index);
	}

	return {
		type:
			type === 'feat'
				? 'added'
				: type === 'fix'
					? 'fixed'
					: type === 'perf'
						? 'improved'
						: 'changed',
		text: text.charAt(0).toUpperCase() + text.slice(1),
		sha: sha.slice(0, 8),
		pr: pr ? Number(pr[1]) : undefined,
	};
}

/** Every version the manifest declared, newest first, with the commits that led to it. */
async function releases(path: string, manifest: string, scopes: string[]): Promise<History> {
	const relative = (target: string) => target.slice(repo.length + 1);
	const [bumpLog, commitLog] = await Promise.all([
		git(['log', '--format=%x1e%H', '-p', '-U0', '--', relative(manifest)]),
		git(['log', '--format=%H\t%aI\t%s', '--', relative(path)]),
	]);
	const bumps = new Map<string, string>();

	for (const block of bumpLog.split('\x1e').slice(1)) {
		const sha = block.slice(0, 40);
		const version = /^\+version = "([^"]+)"/m.exec(block)?.[1];

		if (version) {
			bumps.set(sha, version);
		}
	}

	const commits = commitLog
		.trim()
		.split('\n')
		.filter(Boolean)
		.map((line) => {
			const [sha, date, ...subject] = line.split('\t');

			return { sha, date, subject: subject.join('\t') };
		})
		.reverse();
	const out: Release[] = [];
	const seen = new Set<string>();
	let pending: typeof commits = [];

	for (const commit of commits) {
		pending.push(commit);
		const version = bumps.get(commit.sha);

		if (!version) {
			continue;
		}

		const own = pending.filter((entry) => {
			const scope = /^\w+\(([^)]*)\)/.exec(entry.subject)?.[1];

			return (
				scope !== undefined && scope.split(',').some((part) => scopes.includes(part.trim()))
			);
		});
		const changes = (own.length ? own : [commit])
			.reverse()
			.map((entry) => change(entry.subject, entry.sha));

		pending = [];

		if (seen.has(version)) {
			continue;
		}

		seen.add(version);
		out.push({ version, date: commit.date, sha: commit.sha.slice(0, 8), changes });
	}

	// The page shows recent history; older releases stay a click away on GitHub.
	const created = out[0]?.date;

	return { recent: out.reverse().slice(0, 12), created };
}

async function load(assets: Assets): Promise<Addon[]> {
	const catalog = readToml<CatalogIndex>(join(packages, 'catalog/index.toml'));
	const jobs = sections.flatMap(([section, kind]) =>
		(catalog[section] ?? []).map(async (entry): Promise<Addon> => {
			const path = folderOf(kind, entry);
			const isFolder = statSync(path).isDirectory();
			const manifestPath = isFolder ? join(path, 'manifest.toml') : path;
			const manifest = readToml<Manifest>(manifestPath);
			const slug = isFolder ? basename(path) : basename(path, '.toml');
			const history = await releases(path, manifestPath, [slug, section]);
			const permissions = (manifest.permissions ?? []).map((key) => ({
				key,
				text:
					permissionText[`ASTRAL_PERMISSION_${key.toUpperCase().replace(/\./g, '_')}`] ??
					key,
			}));

			return {
				id: entry.id,
				kind,
				name: entry.name,
				description: entry.description,
				version: entry.version,
				minApi:
					entry.min_api_version && entry.min_api_version !== '0.0.0'
						? entry.min_api_version
						: undefined,
				authors: entry.authors ?? manifest.authors ?? [],
				icon: kind === 'plugin' ? pluginIcon(entry, path, assets) : undefined,
				platforms: /\biOS only\b/.test(entry.description) ? ['iOS'] : ['iOS', 'Android'],
				size: shippedSize(path),
				source: `${github}/tree/main/${path.slice(repo.length + 1)}`,
				remixable: remixSource(kind, path) !== undefined,
				updated: history.recent[0]?.date,
				created: history.created,
				releases: history.recent,
				permissions,
				settings: kind === 'plugin' ? pluginSettings(path) : [],
				theme: kind === 'theme' ? themeDetails(path) : undefined,
				iconPack: kind === 'icon-pack' ? iconPreviews(path, assets) : undefined,
				emojiPack: kind === 'emoji-pack' ? emojiDetails(path, entry.base) : undefined,
				fontPack:
					kind === 'font-pack'
						? {
								faces: Object.entries(manifest.faces ?? {}),
							}
						: undefined,
			};
		}),
	);

	return Promise.all(jobs);
}

/**
 * Serves the addon catalog as `virtual:astral-addons`.
 * @returns The Vite plugin.
 */
export function astralAddons(): Plugin {
	return {
		name: 'astral-addons',
		resolveId: (id) =>
			id === virtualId
				? resolvedId
				: id === countId
					? resolvedCountId
					: id === remixId
						? resolvedRemixId
						: undefined,
		async load(id) {
			if (id === resolvedCountId) {
				const catalog = readToml<CatalogIndex>(join(packages, 'catalog/index.toml'));

				return `export const pluginCount = ${(catalog.plugins ?? []).length};\n`;
			}

			if (id === resolvedRemixId) {
				this.addWatchFile(join(packages, 'catalog/index.toml'));

				return `export const remixes = ${JSON.stringify(remixes())};\n`;
			}

			if (id !== resolvedId) return;

			const assets = new Assets();
			const addons = await load(assets);

			this.addWatchFile(join(packages, 'catalog/index.toml'));
			const imports = assets.paths
				.map((path, index) => `import a${index} from ${JSON.stringify(path)};`)
				.join('\n');
			const data = JSON.stringify(addons).replace(/"__ASSET_(\d+)__"/g, 'a$1');

			return `${imports}\nexport const addons = ${data};\n`;
		},
	};
}

export const repoRoot = repo;
