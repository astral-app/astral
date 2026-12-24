const SAMPLE =
	/^https:\/\/(?:(?:cdn\.discordapp\.com|media\.discordapp\.net)\/attachments\/\d+\/\d+|astral\.llc\/samples)\/(studio-[\w-]+)\.(\w+)(\?.*)?$/;
const POSTER = /[?&]format=webp/;

/**
 * Finds the file behind an attachment that people on the simulated Discord send, which Discord's servers don't have.
 * @param url The attachment's address on Discord.
 * @returns The studio's own copy, or undefined for every other address.
 */
export function sampleFile(url: string): string | undefined {
	const [, name, kind, query = ''] = SAMPLE.exec(url) ?? [];

	if (!name) {
		return undefined;
	}

	return `/samples/${name}.${kind === 'mp4' && POSTER.test(query) ? 'jpg' : kind}`;
}
