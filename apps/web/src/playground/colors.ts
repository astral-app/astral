import { parseToml } from '~/playground/engine/tools';

export type Argb = { a: number; r: number; g: number; b: number };
export type Palette = { tokens: Record<string, string>; raw: Record<string, string> };

export const APP_THEMES = ['dark', 'onyx', 'light', 'ash'] as const;
export type AppTheme = (typeof APP_THEMES)[number];

type SemanticEntry = Partial<Record<AppTheme, [string, number?]>>;
type RawToml = { colors?: Record<string, string> };
type SemanticToml = { colors?: Record<string, SemanticEntry> };
type PhoenixToml = { colors?: Record<string, Partial<Record<AppTheme, string>>> };

/** The phone's CSS variables and the Discord token each one previews. */
export const PREVIEW_TOKENS: Record<string, string> = {
	'--bg': 'BACKGROUND_BASE_LOWER',
	'--surface': 'BACKGROUND_BASE_LOW',
	'--composer': 'BACKGROUND_SURFACE_HIGH',
	'--card': 'BACKGROUND_SURFACE_HIGH',
	'--text': 'TEXT_DEFAULT',
	'--muted': 'TEXT_MUTED',
	'--blurple': 'BRAND_500',
	'--green': 'STATUS_POSITIVE',
	'--red': 'STATUS_DANGER',
	'--divider': 'BORDER_SUBTLE',
};

const FALLBACK_TOKENS: Record<string, string> = {
	BACKGROUND_BASE_LOWEST: 'FF121214',
	BACKGROUND_BASE_LOWER: 'FF1A1A1E',
	BACKGROUND_BASE_LOW: 'FF202024',
	BACKGROUND_SURFACE_HIGH: 'FF242429',
	TEXT_STRONG: 'FFFBFBFB',
	TEXT_DEFAULT: 'FFEFEFF1',
	TEXT_MUTED: 'FF96979E',
	TEXT_LINK: 'FF4D96EE',
	INTERACTIVE_TEXT_DEFAULT: 'FFABACB2',
	CONTROL_BRAND_FOREGROUND: 'FF5865F2',
	STATUS_POSITIVE: 'FF23A55A',
	STATUS_DANGER: 'FFF23F43',
	BRAND_500: 'FF5865F2',
	BORDER_SUBTLE: '1F97979F',
	MENTION_BACKGROUND: '3D5865F2',
};

/** Discord's dark tokens, before the palettes load. */
export const EMPTY_PALETTE: Palette = { tokens: { ...FALLBACK_TOKENS }, raw: {} };

/**
 * Rounds and clamps a channel to 0-255.
 * @param value The channel value.
 * @returns The clamped byte.
 */
export function clampByte(value: number): number {
	return Math.max(0, Math.min(255, Math.round(value)));
}

/**
 * Parses RRGGBB or AARRGGBB, with or without a leading #.
 * @param text The colour text.
 * @returns The colour, or undefined when the text isn't one.
 */
export function parseArgb(text: string | undefined): Argb | undefined {
	const hex = String(text ?? '')
		.replace(/^#/, '')
		.trim();

	if (!/^(?:[0-9a-f]{6}|[0-9a-f]{8})$/i.test(hex)) {
		return undefined;
	}

	const value = Number.parseInt(hex, 16);
	const a = hex.length === 8 ? (value >>> 24) & 255 : 255;

	return { a, r: (value >>> 16) & 255, g: (value >>> 8) & 255, b: value & 255 };
}

function hexByte(value: number): string {
	return clampByte(value).toString(16).padStart(2, '0').toUpperCase();
}

/**
 * Formats a colour as AARRGGBB.
 * @param color The colour.
 * @returns Eight uppercase hex digits.
 */
export function argbHex(color: Argb): string {
	return `${hexByte(color.a)}${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

/**
 * Formats a colour as #RRGGBB, dropping alpha.
 * @param color The colour.
 * @returns The hex colour a native colour input takes.
 */
export function rgbHex(color: Argb): string {
	return `#${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

/**
 * Formats a colour for CSS.
 * @param color The colour.
 * @returns An rgba() string.
 */
export function cssColor(color: Argb): string {
	return `rgba(${clampByte(color.r)}, ${clampByte(color.g)}, ${clampByte(color.b)}, ${(clampByte(color.a) / 255).toFixed(3)})`;
}

/**
 * Blends two colours channel by channel.
 * @param first The colour at amount 0.
 * @param second The colour at amount 1.
 * @param amount How far to move toward the second colour, 0 to 1.
 * @returns The blended colour.
 */
export function mix(first: Argb, second: Argb, amount: number): Argb {
	const weight = Math.max(0, Math.min(1, amount));

	function blend(left: number, right: number): number {
		return left + (right - left) * weight;
	}

	return {
		a: blend(first.a, second.a),
		r: blend(first.r, second.r),
		g: blend(first.g, second.g),
		b: blend(first.b, second.b),
	};
}

// Discord's raw palette writes alpha last (RRGGBBAA).
function rawHex(hex: string): Argb | undefined {
	const raw = hex.replace(/^#/, '');

	if (raw.length === 8) {
		return parseArgb(`${raw.slice(6)}${raw.slice(0, 6)}`);
	}

	return parseArgb(raw);
}

function semanticValue(
	entry: SemanticEntry | undefined,
	raw: Record<string, string>,
	theme: AppTheme,
): string | undefined {
	const [name, opacity] = entry?.[theme] ?? [];
	const hex = name ? raw[name] : undefined;
	const base = hex ? rawHex(hex) : undefined;

	if (!hex || !base) {
		return undefined;
	}

	const ownAlpha = hex.replace(/^#/, '').length === 8;

	return argbHex({ ...base, a: ownAlpha ? base.a : 255 * (opacity ?? 1) });
}

function phoenixValue(
	entry: Partial<Record<AppTheme, string>> | undefined,
	theme: AppTheme,
): string | undefined {
	const hex = entry?.[theme];
	const color = hex ? rawHex(hex) : undefined;

	return color ? argbHex(color) : undefined;
}

/**
 * Loads the tokens read from Phoenix's own binaries, then Discord's raw palette, resolving each token for one app theme.
 * @param fetchText Reads a file from the playground's assets, empty when missing.
 * @param theme The Discord app theme to resolve tokens for.
 * @returns The palette, falling back to the semantic table and built-in tokens.
 */
export async function loadPalette(
	fetchText: (path: string) => Promise<string>,
	theme: AppTheme = 'dark',
): Promise<Palette> {
	const [rawText, semanticText, phoenixText] = await Promise.all([
		fetchText('palettes/discord-raw.toml'),
		fetchText('palettes/discord-semantic.toml'),
		fetchText('palettes/phoenix-tokens.toml'),
	]);
	const raw = rawText ? (parseToml<RawToml>(rawText).colors ?? {}) : {};
	const semantic = semanticText ? (parseToml<SemanticToml>(semanticText).colors ?? {}) : {};
	const tokens = { ...FALLBACK_TOKENS };

	for (const [name, entry] of Object.entries(semantic)) {
		const value = semanticValue(entry, raw, theme);

		if (value) {
			tokens[name] = value;
		}
	}

	const phoenix = phoenixText ? (parseToml<PhoenixToml>(phoenixText).colors ?? {}) : {};

	for (const [name, entry] of Object.entries(phoenix)) {
		const value = phoenixValue(entry, theme);

		if (value) {
			tokens[name] = value;
		}
	}

	const rawTokens: Record<string, string> = {};

	for (const [name, hex] of Object.entries(raw)) {
		const color = rawHex(String(hex));

		if (color) {
			rawTokens[name] = argbHex(color);
		}
	}

	return { tokens, raw: rawTokens };
}

/**
 * Looks a token up in the semantic tokens, then the raw palette, then the fallbacks.
 * @param palette The loaded palette.
 * @param name The token name.
 * @returns Its AARRGGBB value, or undefined when unknown.
 */
export function tokenNamed(palette: Palette, name: string): string | undefined {
	return palette.tokens[name] ?? palette.raw[name] ?? FALLBACK_TOKENS[name];
}
