const SAMPLE =
	/^https:\/\/(?:(?:cdn\.discordapp\.com|media\.discordapp\.net)\/attachments\/\d+\/\d+|astral\.llc\/samples)\/(studio-[\w-]+)\.(\w+)(\?.*)?$/;
const POSTER = /[?&]format=webp/;
const PICKED = /^picked:\/\/p(\d+)$/;
const PICKED_VIDEO = /^https:\/\/media\.discordapp\.net\/astral-picked\//;
const VIDEO = '/samples/studio-clip.mp4';
const PICKED_POSTERS = ['/samples/studio-photo.jpg', '/samples/studio-clip.jpg'];

/**
 * Finds the file behind an attachment on the simulated Discord or in the phone's photo library, which no server has.
 * @param url The attachment's address on Discord.
 * @returns The studio's own copy, or undefined for every other address.
 */
export function sampleFile(url: string): string | undefined {
	const [, place] = PICKED.exec(url) ?? [];

	if (place) {
		return PICKED_POSTERS[Number(place) - 1] ?? PICKED_POSTERS.at(-1);
	}

	if (PICKED_VIDEO.test(url)) {
		return VIDEO;
	}

	const [, name, kind, query = ''] = SAMPLE.exec(url) ?? [];

	if (!name) {
		return undefined;
	}

	return `/samples/${name}.${kind === 'mp4' && POSTER.test(query) ? 'jpg' : kind}`;
}
