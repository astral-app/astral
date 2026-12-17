export type Color = string | number;

/**
 * A colour as CSS.
 * @param color A CSS string, an ARGB number or a token name.
 * @param fallback Used when there is no colour.
 * @returns The CSS colour.
 */
export function css(color: Color | undefined | null, fallback = ''): string {
	if (color === undefined || color === null || color === '') {
		return fallback;
	}

	if (color === 'text') {
		return 'var(--text)';
	}

	if (color === 'surface') {
		return 'var(--composer)';
	}

	if (typeof color === 'number') {
		const argb = color >>> 0;
		const alpha = ((argb >>> 24) & 255) / 255;

		return `rgba(${(argb >>> 16) & 255}, ${(argb >>> 8) & 255}, ${argb & 255}, ${alpha.toFixed(3)})`;
	}

	return color;
}
