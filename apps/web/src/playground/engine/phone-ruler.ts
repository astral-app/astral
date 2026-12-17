const FONT = 'gg sans';
const FOLDER = '/discord-fonts';
const FACES: [weight: number, file: string][] = [
	[400, 'ggsans-Normal'],
	[500, 'ggsans-Medium'],
	[600, 'ggsans-Semibold'],
	[700, 'ggsans-Bold'],
];
const GUESSED_WIDTH = 0.55;

const ruler = new OffscreenCanvas(1, 1).getContext('2d');

for (const [weight, file] of FACES) {
	const face = new FontFace(
		FONT,
		`url(${new URL(`${FOLDER}/${file}.woff2`, self.location.origin).href})`,
		{
			weight: String(weight),
		},
	);

	face.load()
		.then((loaded) => (self as unknown as { fonts: FontFaceSet }).fonts.add(loaded))
		.catch((error: Error) =>
			console.warn(`Failed to load ${file} for measuring:`, error.message),
		);
}

/**
 * Measures a line of text in Discord's font, as the phone does for plugins that place text themselves.
 * @param text The text.
 * @param size The font size in points.
 * @param weight The font weight.
 * @returns The width in points.
 */
export function measureWidth(text: string, size: number, weight: number): number {
	if (!ruler) {
		return text.length * size * GUESSED_WIDTH;
	}

	ruler.font = `${weight || 400} ${size}px "${FONT}", system-ui, sans-serif`;

	return ruler.measureText(text).width;
}
