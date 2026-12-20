import type { PhoenixNode } from '~/studio/engine/preview';
import type { Palette } from '~/studio/colors';
import type { Theme } from '~/studio/theme';
import type { JsonValue } from '~/json';

export type PickedColour = { prop: string; argb: string; tokens: string[]; closest: boolean };

const COLOUR_PROPS = ['color', 'background', 'tint', 'borderColor', 'placeholderColor'];
const SPAN_COLOUR_PROPS = ['color', 'bg'];
const CSS_HEX = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i;
const CLOSEST_TOKENS = 3;
const CLOSEST_DISTANCE = 48;

/**
 * Turns a drawn `#RRGGBBAA` colour into the AARRGGBB form themes and palettes use.
 * @param value The prop value.
 * @returns The colour, or undefined when the value is not a hex colour.
 */
export function argbOf(value: JsonValue | undefined): string | undefined {
	const match = typeof value === 'string' ? CSS_HEX.exec(value) : null;

	return match ? `${match[2] ?? 'FF'}${match[1]}`.toUpperCase() : undefined;
}

function spanColours(spans: JsonValue | undefined): [string, string][] {
	if (!Array.isArray(spans)) {
		return [];
	}

	return spans.flatMap((span) =>
		span && typeof span === 'object' && !Array.isArray(span)
			? SPAN_COLOUR_PROPS.flatMap((prop): [string, string][] => {
					const argb = argbOf(span[prop]);

					return argb ? [[`text ${prop}`, argb]] : [];
				})
			: [],
	);
}

function drawnColours(node: PhoenixNode): [string, string][] {
	const own = COLOUR_PROPS.flatMap((prop): [string, string][] => {
		const argb = argbOf(node.props[prop]);

		return argb ? [[prop, argb]] : [];
	});

	return [...own, ...spanColours(node.props.spans)];
}

/**
 * Names the Discord colour tokens a value is drawn from: tokens holding it, and tokens the theme maps onto it.
 * @param palette The loaded palette.
 * @param theme The open theme.
 * @param argb The drawn colour.
 * @returns The token names, most specific first.
 */
export function tokensFor(palette: Palette, theme: Theme, argb: string): string[] {
	const mappedFrom = new Set(
		theme.colors
			.filter((entry) => entry.to.toUpperCase() === argb)
			.map((entry) => entry.from.toUpperCase()),
	);
	const named = Object.entries(palette.tokens)
		.filter(([, value]) => value.toUpperCase() === argb || mappedFrom.has(value.toUpperCase()))
		.map(([name]) => name);

	return [...new Set(named)];
}

function channels(argb: string): number[] {
	return [2, 4, 6].map((start) => Number.parseInt(argb.slice(start, start + 2), 16));
}

function distance(left: string, right: string): number {
	const [a, b] = [channels(left), channels(right)];

	return Math.hypot(...a.map((value, index) => value - (b[index] ?? 0)));
}

/**
 * Names the tokens nearest a colour no token holds exactly, as a theme's tint shifts every drawn colour.
 * @param palette The loaded palette.
 * @param argb The drawn colour.
 * @returns Up to three token names, nearest first.
 */
export function closestTokens(palette: Palette, argb: string): string[] {
	return Object.entries(palette.tokens)
		.map(([name, value]) => ({ name, gap: distance(value.toUpperCase(), argb) }))
		.filter(({ gap }) => gap <= CLOSEST_DISTANCE)
		.toSorted((left, right) => left.gap - right.gap)
		.slice(0, CLOSEST_TOKENS)
		.map(({ name }) => name);
}

/**
 * Every colour a node draws, deduplicated, with the tokens each comes from.
 * @param node The node picked on the phone.
 * @param palette The loaded palette.
 * @param theme The open theme.
 * @returns One entry per distinct colour.
 */
export function pickedColours(node: PhoenixNode, palette: Palette, theme: Theme): PickedColour[] {
	const seen = new Set<string>();

	return drawnColours(node).flatMap(([prop, argb]) => {
		if (seen.has(argb)) {
			return [];
		}

		seen.add(argb);

		const exact = tokensFor(palette, theme, argb);

		return [
			exact.length > 0
				? { prop, argb, tokens: exact, closest: false }
				: { prop, argb, tokens: closestTokens(palette, argb), closest: true },
		];
	});
}
