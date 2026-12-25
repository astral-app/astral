const SIZE = 256;
const SVG = 'image/svg+xml';
const PNG = 'image/png';
const RIFF_HEAD = 64;

/**
 * Says whether a picture moves.
 * @param type Its MIME type.
 * @param bytes Its contents.
 * @returns True for a GIF, and for a WebP with more than one frame.
 */
export function moves(type: string, bytes: Uint8Array): boolean {
	const head = new TextDecoder('latin1').decode(bytes.subarray(0, RIFF_HEAD));

	return type === 'image/gif' || (type === 'image/webp' && head.includes('ANIM'));
}

function sized(drawing: string): string {
	const page = new DOMParser().parseFromString(drawing, SVG);
	const root = page.documentElement;

	if (root.localName !== 'svg') {
		throw new Error("It isn't a drawing.");
	}

	const [width, height] = [root.getAttribute('width'), root.getAttribute('height')].map((side) =>
		Number.parseFloat(side ?? ''),
	);

	if (!root.hasAttribute('viewBox') && width > 0 && height > 0) {
		root.setAttribute('viewBox', `0 0 ${width} ${height}`);
	}

	root.setAttribute('width', String(SIZE));
	root.setAttribute('height', String(SIZE));

	return new XMLSerializer().serializeToString(page);
}

/**
 * Turns a drawing or the first frame of a moving picture into a PNG.
 * @param type The picture's MIME type.
 * @param bytes Its contents.
 * @returns The PNG's contents.
 */
export async function drawnAsPng(
	type: string,
	bytes: Uint8Array<ArrayBuffer>,
): Promise<Uint8Array<ArrayBuffer>> {
	const source = type === SVG ? sized(new TextDecoder().decode(bytes)) : bytes;
	const url = URL.createObjectURL(new Blob([source], { type }));

	try {
		const picture = new Image();

		picture.src = url;
		await picture.decode();

		const scale = Math.min(SIZE / picture.naturalWidth, SIZE / picture.naturalHeight, 1);
		const width = Math.max(1, Math.round(picture.naturalWidth * scale));
		const height = Math.max(1, Math.round(picture.naturalHeight * scale));
		const canvas = new OffscreenCanvas(width, height);

		canvas.getContext('2d')?.drawImage(picture, 0, 0, width, height);

		const drawn = await canvas.convertToBlob({ type: PNG });

		return new Uint8Array(await drawn.arrayBuffer());
	} finally {
		URL.revokeObjectURL(url);
	}
}
