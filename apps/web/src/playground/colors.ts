import { parseToml } from '~/playground/engine/tools';

import { type Argb, argbHex, parseArgb } from './argb';
import type { GradientPreset } from './gradient-themes';
import type { PhonePlatform } from './session';

const PHOENIX_TOKENS: Record<PhonePlatform, string> = {
	ios: 'palettes/phoenix-tokens.toml',
	android: 'palettes/phoenix-tokens-android.toml',
};

export { type Argb, argbHex, clampByte, cssColor, mix, parseArgb, rgbHex } from './argb';
export { type GradientPreset, gradientColorAt, withGradient } from './gradient-themes';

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
 * @param platform The phone whose Phoenix binary the tokens come from.
 * @returns The palette, falling back to the semantic table and built-in tokens.
 */
export async function loadPalette(
	fetchText: (path: string) => Promise<string>,
	theme: AppTheme = 'dark',
	platform: PhonePlatform = 'ios',
): Promise<Palette> {
	const [rawText, semanticText, phoenixText] = await Promise.all([
		fetchText('palettes/discord-raw.toml'),
		fetchText('palettes/discord-semantic.toml'),
		fetchText(PHOENIX_TOKENS[platform]),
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

type GradientToml = { presets?: Record<string, Omit<GradientPreset, 'id'>> };

/**
 * Loads Discord's gradient theme presets.
 * @param fetchText Reads a file from the playground's assets, empty when missing.
 * @returns The presets in Discord's order, empty when the file is missing.
 */
export async function loadGradientPresets(
	fetchText: (path: string) => Promise<string>,
): Promise<GradientPreset[]> {
	const text = await fetchText('palettes/gradient-presets.toml');
	const presets = text ? (parseToml<GradientToml>(text).presets ?? {}) : {};

	return Object.entries(presets).map(([id, preset]) => ({ ...preset, id }));
}
