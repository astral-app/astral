const NARROW = 'iiiiiiii';
const WIDE = 'WWWWWWWW';
const MEASURED_FAMILY = 'astral-measured-font';
const TOLERANCE = 0.5;

/**
 * Whether a font's narrow and wide letters take the same room, as code needs.
 * @param url The address of the font.
 * @returns True for a monospaced font, and for one the browser cannot load.
 */
export async function hasEqualWidths(url: string): Promise<boolean> {
	const context = document.createElement('canvas').getContext('2d');
	const font = new FontFace(MEASURED_FAMILY, `url(${JSON.stringify(url)})`);

	if (!context) {
		return true;
	}

	try {
		document.fonts.add(await font.load());
		context.font = `16px "${MEASURED_FAMILY}"`;

		const difference = context.measureText(WIDE).width - context.measureText(NARROW).width;

		return Math.abs(difference) < TOLERANCE;
	} catch {
		return true;
	} finally {
		document.fonts.delete(font);
	}
}
