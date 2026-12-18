const GUESSED_WIDTH = 0.55;
const PIXEL_SIZE = /(\d+(?:\.\d+)?)px/;

const ruler = new OffscreenCanvas(1, 1).getContext('2d');

/**
 * Measures text that gg sans has no glyphs for, in the system fonts the browser falls back to.
 * @param text The text.
 * @param font The CSS font shorthand it is drawn in.
 * @returns The width in points.
 */
export function measureInFont(text: string, font: string): number {
	if (!ruler) {
		return [...text].length * Number(PIXEL_SIZE.exec(font)?.[1] ?? 16) * GUESSED_WIDTH;
	}

	ruler.font = font;
	ruler.fontKerning = 'normal';

	return ruler.measureText(text).width;
}
