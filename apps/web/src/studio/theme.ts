import type { TomlTable } from '~/studio/engine/tools';

import type * as rust from './engine/rust/studio-theme.gen';
import { previewTheme, readTheme, writeTheme } from './engine/tools';
import type { Palette } from './colors';

/** The surface groups a theme can tint on their own. */
export const SURFACES = [
	'backgrounds',
	'text',
	'accents',
] as const satisfies readonly (keyof rust.Surfaces)[];

/** What an `[[elements]]` rule says about one element of Discord's layout. */
export type ElementRule = TomlTable & { id: string };

export type Theme = Omit<rust.Theme, 'elements'> & { elements: ElementRule[] };

/**
 * A theme that changes nothing.
 * @returns A fresh default theme.
 */
export function emptyTheme(): Theme {
	return themeFromToml('');
}

/**
 * Serialises a theme.
 * @param theme The theme.
 * @returns Its TOML text.
 */
export function themeToml(theme: Theme): string {
	return writeTheme(theme as rust.Theme);
}

/**
 * Parses theme TOML, filling missing keys with defaults.
 * @param text The TOML text.
 * @returns The theme. Throws on invalid TOML.
 */
export function themeFromToml(text: string): Theme {
	return readTheme(text) as Theme;
}

/**
 * Previews a theme on the simulated phone.
 * @param theme The theme.
 * @param palette Discord's palette, to resolve the tokens the phone draws with.
 * @returns Its CSS properties, and one loud colour for each variable it leaves alone.
 */
export function themePreview(theme: Theme, palette: Palette): rust.Preview {
	return previewTheme(theme as rust.Theme, palette.tokens);
}
