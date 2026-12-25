import { parseToml, stringifyToml, type TomlTable } from '~/studio/engine/tools';

import {
	PREVIEW_TOKENS,
	cssColor,
	mix,
	parseArgb,
	tokenNamed,
	type Argb,
	type Palette,
} from './colors';
import { slug } from './export';

/** The surface groups a theme can tint on their own. */
export const SURFACES = ['backgrounds', 'text', 'accents'] as const;
export type SurfaceName = (typeof SURFACES)[number];

export type ColorMapping = { from: string; to: string };
export type Surface = { color: string; saturation: number };
export type Tint = { color: string; saturation: number; neutral: number };

/** What an `[[elements]]` rule says about one element of Discord's layout. */
export type ElementRule = TomlTable & { id: string };

export type Theme = {
	name: string;
	version: string;
	description: string;
	colors: ColorMapping[];
	gradient: string[];
	image: string;
	animation: string;
	opacity: number;
	tint: Tint;
	surfaces: Record<SurfaceName, Surface>;
	radius: number;
	font: number;
	elements: ElementRule[];
	extra: TomlTable;
};

type ThemeToml = {
	name?: string;
	version?: string;
	description?: string;
	colors?: Record<string, string>;
	background?: { gradient?: string[]; image?: string; animation?: string; opacity?: number };
	tint?: Partial<Tint> & Partial<Record<SurfaceName, Partial<Surface>>>;
	radius?: { scale?: number };
	font?: { scale?: number };
	elements?: TomlTable[];
};

type Known = { [key: string]: true | Known };

const SURFACE_KEYS: Known = { color: true, saturation: true };
const KNOWN: Known = {
	id: true,
	name: true,
	version: true,
	description: true,
	colors: true,
	background: { gradient: true, image: true, animation: true, opacity: true },
	tint: {
		color: true,
		saturation: true,
		neutral: true,
		...Object.fromEntries(SURFACES.map((name) => [name, SURFACE_KEYS])),
	},
	radius: { scale: true },
	font: { scale: true },
	elements: true,
};
const EXTRA_CONTENT = ['tokens', 'background'];

/**
 * A theme that changes nothing.
 * @returns A fresh default theme.
 */
export function emptyTheme(): Theme {
	return {
		name: 'My Theme',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		colors: [],
		gradient: [],
		image: '',
		animation: '',
		opacity: 1,
		tint: { color: '', saturation: 0.4, neutral: 0.3 },
		surfaces: {
			backgrounds: { color: '', saturation: 0 },
			text: { color: '', saturation: 0 },
			accents: { color: '', saturation: 0 },
		},
		radius: 1,
		font: 1,
		elements: [],
		extra: {},
	};
}

function isTable(value: unknown): value is TomlTable {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function withoutKnown(table: TomlTable, known: Known): TomlTable {
	const extra: TomlTable = {};

	for (const [key, value] of Object.entries(table)) {
		const inside = known[key];

		if (!inside) {
			extra[key] = value;
		} else if (inside !== true && isTable(value)) {
			const rest = withoutKnown(value, inside);

			if (Object.keys(rest).length > 0) {
				extra[key] = rest;
			}
		}
	}

	return extra;
}

function withExtra<T extends TomlTable>(table: T, extra: TomlTable): T {
	const merged: TomlTable = { ...table };

	for (const [key, value] of Object.entries(extra)) {
		const written = merged[key];

		merged[key] = isTable(written) && isTable(value) ? withExtra(written, value) : value;
	}

	return merged as T;
}

/**
 * Whether the theme changes anything the phone draws.
 * @param theme The theme.
 * @returns True when it maps, tints, scales, restyles or sets a background.
 */
export function hasThemeContent(theme: Theme): boolean {
	return (
		theme.colors.length > 0 ||
		theme.gradient.length > 0 ||
		Boolean(theme.image) ||
		Boolean(theme.animation) ||
		theme.elements.length > 0 ||
		Boolean(theme.tint.color) ||
		SURFACES.some((name) => Boolean(theme.surfaces[name].color)) ||
		EXTRA_CONTENT.some((key) => key in theme.extra) ||
		theme.radius !== 1 ||
		theme.font !== 1
	);
}

function surfaceTables(theme: Theme): TomlTable {
	const tables: TomlTable = {};

	for (const name of SURFACES) {
		const surface = theme.surfaces[name];

		if (surface.color) {
			tables[name] = { color: surface.color, saturation: surface.saturation };
		}
	}

	return tables;
}

/**
 * The theme as the TOML table astral reads, leaving out defaults and keeping what the builder has no controls for.
 * @param theme The theme.
 * @returns The table, with the id derived from the name.
 */
export function themeTable(theme: Theme): TomlTable & { id: string } {
	const table: TomlTable & { id: string } = {
		id: slug(theme.name, 'my-theme'),
		name: theme.name,
		version: theme.version,
		description: theme.description,
	};
	const colors = Object.fromEntries(
		theme.colors
			.filter((entry) => parseArgb(entry.from) && parseArgb(entry.to))
			.map((entry) => [entry.from.toUpperCase(), entry.to.toUpperCase()]),
	);

	if (Object.keys(colors).length > 0) {
		table.colors = colors;
	}

	const background: TomlTable = {};

	if (theme.gradient.length > 0) {
		background.gradient = [...theme.gradient];
	}

	if (theme.image) {
		background.image = theme.image;
	}

	if (theme.animation) {
		background.animation = theme.animation;
	}

	if (theme.image || theme.opacity !== 1) {
		background.opacity = theme.opacity;
	}

	if (Object.keys(background).length > 0) {
		table.background = background;
	}

	const tint = { ...(theme.tint.color ? theme.tint : {}), ...surfaceTables(theme) };

	if (Object.keys(tint).length > 0) {
		table.tint = tint;
	}

	if (theme.radius !== 1) {
		table.radius = { scale: theme.radius };
	}

	if (theme.font !== 1) {
		table.font = { scale: theme.font };
	}

	if (theme.elements.length > 0) {
		table.elements = theme.elements.map((rule) => ({ ...rule }));
	}

	return withExtra(table, theme.extra);
}

/**
 * Serialises a theme.
 * @param theme The theme.
 * @returns Its TOML text.
 */
export function themeToml(theme: Theme): string {
	return stringifyToml(themeTable(theme));
}

/**
 * Parses theme TOML, filling missing keys with defaults.
 * @param text The TOML text.
 * @returns The theme. Throws on invalid TOML.
 */
export function themeFromToml(text: string): Theme {
	const table = parseToml<ThemeToml>(text);
	const theme = emptyTheme();

	theme.name = table.name ?? theme.name;
	theme.version = table.version ?? theme.version;
	theme.description = table.description ?? theme.description;
	theme.colors = Object.entries(table.colors ?? {}).map(([from, to]) => ({
		from,
		to: String(to),
	}));
	theme.gradient = (table.background?.gradient ?? []).map(String);
	theme.image = table.background?.image ?? '';
	theme.animation = table.background?.animation ?? '';
	theme.opacity = table.background?.opacity ?? 1;
	theme.elements = (table.elements ?? []).map((rule) => ({ ...rule, id: String(rule.id ?? '') }));

	const tint = table.tint ?? {};

	theme.tint = {
		color: tint.color ?? '',
		saturation: tint.saturation ?? 0.4,
		neutral: tint.neutral ?? 0.3,
	};

	for (const name of SURFACES) {
		theme.surfaces[name] = {
			color: tint[name]?.color ?? '',
			saturation: tint[name]?.saturation ?? 0,
		};
	}

	theme.radius = table.radius?.scale ?? 1;
	theme.font = table.font?.scale ?? 1;
	theme.extra = withoutKnown(table, KNOWN);

	return theme;
}

const SURFACE_OF: Record<string, SurfaceName> = {
	'--bg': 'backgrounds',
	'--surface': 'backgrounds',
	'--composer': 'backgrounds',
	'--card': 'backgrounds',
	'--divider': 'backgrounds',
	'--text': 'text',
	'--muted': 'text',
	'--blurple': 'accents',
	'--green': 'accents',
	'--red': 'accents',
};

function tinted(color: Argb, theme: Theme, variable: string): Argb {
	const surfaceName = SURFACE_OF[variable];
	const surface = surfaceName ? theme.surfaces[surfaceName] : undefined;
	const own = surface?.color ? parseArgb(surface.color) : undefined;

	if (surface && own) {
		return mix(color, { ...own, a: color.a }, surface.saturation);
	}

	const base = theme.tint.color ? parseArgb(theme.tint.color) : undefined;

	if (!base || surfaceName === 'accents') {
		return color;
	}

	return mix(color, { ...base, a: color.a }, theme.tint.saturation * theme.tint.neutral);
}

function previewColor(
	theme: Theme,
	palette: Palette,
	variable: string,
	token: string,
): Argb | undefined {
	const original = tokenNamed(palette, token);
	const mapped = theme.colors.find((entry) => entry.from.toUpperCase() === original);
	const explicit = mapped ? parseArgb(mapped.to) : undefined;

	if (explicit) {
		return explicit;
	}

	const color = parseArgb(original);

	return color ? tinted(color, theme, variable) : undefined;
}

const UNTHEMED_COLOR = '#ff2bd6';

function themed(theme: Theme, palette: Palette, variable: string, token: string): boolean {
	const original = parseArgb(tokenNamed(palette, token));
	const shown = previewColor(theme, palette, variable, token);

	return Boolean(shown) && (!original || cssColor(shown as Argb) !== cssColor(original));
}

/**
 * The phone's colour variables the theme leaves as Discord draws them.
 * @param theme The theme.
 * @param palette Discord's palette.
 * @returns The CSS variables the theme does not change.
 */
export function unthemedVariables(theme: Theme, palette: Palette): string[] {
	return Object.entries(PREVIEW_TOKENS)
		.filter(([variable, token]) => !themed(theme, palette, variable, token))
		.map(([variable]) => variable);
}

/**
 * Paints every colour the theme leaves unchanged in one loud colour, so the gaps show on the phone.
 * @param theme The theme.
 * @param palette Discord's palette.
 * @returns Inline style properties for the unthemed variables.
 */
export function coverageStyle(theme: Theme, palette: Palette): Record<string, string> {
	return Object.fromEntries(
		unthemedVariables(theme, palette).map((variable) => [variable, UNTHEMED_COLOR]),
	);
}

function backgroundLayers(theme: Theme, base: string): string[] {
	const layers: string[] = [];

	if (theme.image) {
		const veil = `color-mix(in srgb, ${base} ${Math.round((1 - theme.opacity) * 100)}%, transparent)`;

		layers.push(
			`linear-gradient(${veil}, ${veil})`,
			`center / cover no-repeat url(${JSON.stringify(theme.image)})`,
		);
	}

	const stops = theme.gradient
		.map((stop) => parseArgb(stop))
		.filter((stop): stop is Argb => Boolean(stop));

	if (stops.length > 1) {
		layers.push(`linear-gradient(180deg, ${stops.map(cssColor).join(', ')})`);
	} else if (stops.length === 1) {
		layers.push(`linear-gradient(${cssColor(stops[0])}, ${cssColor(stops[0])})`);
	}

	return layers;
}

/**
 * The CSS variables that preview a theme on the simulated phone.
 * @param theme The theme.
 * @param palette Discord's palette, to resolve the tokens the phone draws with.
 * @returns Inline style properties, empty when the theme changes nothing.
 */
export function themeStyle(theme: Theme, palette: Palette): Record<string, string> {
	if (!hasThemeContent(theme)) {
		return {};
	}

	const style: Record<string, string> = {};
	let base = 'var(--bg)';

	for (const [variable, token] of Object.entries(PREVIEW_TOKENS)) {
		const color = previewColor(theme, palette, variable, token);

		if (!color) {
			continue;
		}

		style[variable] = cssColor(color);

		if (variable === '--bg') {
			base = style[variable];
		}
	}

	const layers = backgroundLayers(theme, base);

	if (layers.length > 0) {
		style.background = layers.join(', ');
	}

	style['--font-scale'] = String(theme.font);
	style['--radius-scale'] = String(theme.radius);

	return style;
}
