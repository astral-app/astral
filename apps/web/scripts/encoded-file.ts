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
 * @param request The request.
 * @returns The older file's SHA-256 in hex, or undefined when the browser has none or takes no differences.
 */
export function availableDictionary(request: Request): string | undefined {
	const [, encoded] =
		/^:([\w+/]+=*):$/.exec(request.headers.get('available-dictionary') ?? '') ?? [];

	if (!encoded || !takes(DIFFERENCE, request.headers.get('accept-encoding'))) {
		return undefined;
	}

	const hash = Buffer.from(encoded, 'base64');

	return hash.length === SHA256_LENGTH ? hash.toString('hex') : undefined;
}

/**
 * Answers with only what changed since the file a browser still has, or with the whole file.
 * @param request The request.
 * @param differences What turns older files into this one, by their SHA-256.
 * @param match The addresses this file can be an older file for.
 * @param whole The answer with the whole file.
 * @returns The response.
 */
export function changedFile(
	request: Request,
	differences: Map<string, Bun.BunFile>,
	match: string,
	whole: Response,
): Response {
	const { headers } = whole;

	headers.set('use-as-dictionary', `match="${match}"`);
	headers.set('vary', 'accept-encoding, available-dictionary');

	const difference = differences.get(availableDictionary(request) ?? '');

	if (!difference) {
		return whole;
	}

	headers.set('content-encoding', DIFFERENCE);

	return new Response(difference, { headers });
}

/**
 * Answers with a file's Brotli copy where the request takes one, otherwise with the file.
 * @param request The request.
 * @param file The file.
 * @param compressed Its Brotli copy.
 * @param headers The headers both carry.
 * @returns The response.
 */
export function encodedFile(
	request: Request,
	file: Bun.BunFile,
	compressed: Bun.BunFile,
	headers: Record<string, string>,
): Response {
	const varied = { ...headers, 'content-type': file.type, vary: 'accept-encoding' };

	return takesBrotli(request.headers.get('accept-encoding'))
		? new Response(compressed, { headers: { ...varied, 'content-encoding': BROTLI } })
		: new Response(file, { headers: varied });
}
