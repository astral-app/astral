export type Argb = { a: number; r: number; g: number; b: number };

function clampByte(value: number): number {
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
