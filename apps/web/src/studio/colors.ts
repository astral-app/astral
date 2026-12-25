import type { GradientPreset, Palette } from './engine/rust/studio-palette.gen';
import { gradientPresets, resolvePalette } from './engine/tools';
import type { PhonePlatform } from './session';

export { type Argb, argbHex, cssColor, parseArgb, rgbHex } from './argb';
export type { GradientPreset, Palette };

const PHOENIX_TOKENS: Record<PhonePlatform, string> = {
	ios: 'palettes/phoenix-tokens.toml',
	android: 'palettes/phoenix-tokens-android.toml',
};

export const APP_THEMES = ['dark', 'onyx', 'light', 'ash'] as const;
export type AppTheme = (typeof APP_THEMES)[number];

/**
 * Discord's dark tokens, before the palettes load.
 * @returns The palette.
 */
export function emptyPalette(): Palette {
	return resolvePalette({ raw: '', semantic: '', phoenix: '', theme: 'dark' });
}

/**
 * Loads the tokens read from Phoenix's own binaries, then Discord's raw palette, resolving each token for one app theme.
 * @param fetchText Reads a file from the studio's assets, empty when missing.
 * @param theme The Discord app theme to resolve tokens for.
 * @param platform The phone whose Phoenix binary the tokens come from.
 * @param gradient A Nitro gradient theme to tint the backgrounds with.
 * @returns The palette, falling back to the semantic table and built-in tokens.
 */
export async function loadPalette(
	fetchText: (path: string) => Promise<string>,
	theme: AppTheme = 'dark',
	platform: PhonePlatform = 'ios',
	gradient?: GradientPreset,
): Promise<Palette> {
	const [raw, semantic, phoenix] = await Promise.all([
		fetchText('palettes/discord-raw.toml'),
		fetchText('palettes/discord-semantic.toml'),
		fetchText(PHOENIX_TOKENS[platform]),
	]);

	return resolvePalette({ raw, semantic, phoenix, theme, gradient });
}

/**
 * Looks a token up in the semantic tokens, then the raw palette.
 * @param palette The loaded palette.
 * @param name The token name.
 * @returns Its AARRGGBB value, or undefined when unknown.
 */
export function tokenNamed(palette: Palette, name: string): string | undefined {
	return palette.tokens[name] ?? palette.raw[name];
}

/**
 * Loads Discord's gradient theme presets.
 * @param fetchText Reads a file from the studio's assets, empty when missing.
 * @returns The presets in Discord's order, empty when the file is missing.
 */
export async function loadGradientPresets(
	fetchText: (path: string) => Promise<string>,
): Promise<GradientPreset[]> {
	return gradientPresets(await fetchText('palettes/gradient-presets.toml'));
}
