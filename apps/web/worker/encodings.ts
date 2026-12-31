const BROTLI = 'br';
const DIFFERENCE = 'dcz';
const SHA256_LENGTH = 32;

function takes(encoding: string, accepted: string | null): boolean {
	return (accepted ?? '').split(',').some((entry) => {
		const [name = '', ...parameters] = entry.split(';').map((part) => part.trim());

		return (
			name.toLowerCase() === encoding &&
			!parameters.some((parameter) => /^q=0(?:\.0*)?$/i.test(parameter))
		);
	});
}

/**
 * Whether a request takes Brotli.
 * @param accepted Its `accept-encoding` header.
 * @returns True when Brotli is listed and not refused.
 */
export function takesBrotli(accepted: string | null): boolean {
	return takes(BROTLI, accepted);
}

/**
 * Names the older file a browser still has and can build on.
 * @param accepted The request's `accept-encoding` header.
 * @param available Its `available-dictionary` header.
 * @returns The older file's SHA-256 in hex, or undefined when the browser has none or takes no differences.
 */
export function availableDictionary(
	accepted: string | null,
	available: string | null,
): string | undefined {
	const [, encoded] = /^:([\w+/]+=*):$/.exec(available ?? '') ?? [];

	if (!encoded || !takes(DIFFERENCE, accepted)) {
		return undefined;
	}

	const hash = Array.from(atob(encoded), (letter) =>
		letter.charCodeAt(0).toString(16).padStart(2, '0'),
	);

	return hash.length === SHA256_LENGTH ? hash.join('') : undefined;
}
