import { type Argb, argbHex, mix, parseArgb } from './argb';
import type { Palette } from './colors';

/** One of Discord's Nitro gradient themes: a base theme tinted by a gradient. */
export type GradientPreset = {
	id: string;
	name: string;
	theme: 'light' | 'dark';
	angle: number;
	midpoint: number;
	colors: string[];
	positions: number[];
};

const GRADIENT_SHARE: Record<GradientPreset['theme'], number> = { dark: 0.2, light: 0.4 };
const GRADIENT_TINTED_PREFIX = 'BACKGROUND_';

/**
 * Reads a gradient's colour at a position, interpolating between its stops.
 * @param palette The loaded palette, for the stops' raw colours.
 * @param preset The gradient theme.
 * @param percent The position along the gradient, 0 to 100.
 * @returns The colour, or undefined when a stop's colour is unknown.
 */
export function gradientColorAt(
	palette: Palette,
	preset: GradientPreset,
	percent: number,
): Argb | undefined {
	const stops = preset.colors.map((token) => parseArgb(palette.raw[token]));

	if (stops.length === 0 || stops.some((stop) => !stop)) {
		return undefined;
	}

	const colors = stops as Argb[];
	const positions = preset.positions;
	const last = colors.length - 1;

	if (percent <= positions[0]) {
		return colors[0];
	}

	if (percent >= positions[last]) {
		return colors[last];
	}

	const after = positions.findIndex((position) => position >= percent);
	const span = positions[after] - positions[after - 1];
	const amount = span > 0 ? (percent - positions[after - 1]) / span : 0;

	return mix(colors[after - 1], colors[after], amount);
}

/**
 * Tints a base theme's background tokens the way Discord does for a gradient theme: the gradient's colour at the preset's midpoint, mixed in at 20% on dark and 40% on light.
 * @param palette The palette of the preset's base theme.
 * @param preset The gradient theme.
 * @returns A palette with its background tokens tinted.
 */
export function withGradient(palette: Palette, preset: GradientPreset): Palette {
	const tint = gradientColorAt(palette, preset, preset.midpoint);

	if (!tint) {
		return palette;
	}

	const share = GRADIENT_SHARE[preset.theme];
	const tokens = { ...palette.tokens };

	for (const [name, value] of Object.entries(tokens)) {
		const base = name.startsWith(GRADIENT_TINTED_PREFIX) ? parseArgb(value) : undefined;

		if (base) {
			tokens[name] = argbHex({ ...mix(base, tint, share), a: base.a });
		}
	}

	return { ...palette, tokens };
}
