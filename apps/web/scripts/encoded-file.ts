import { availableDictionary, takesBrotli } from '../worker/encodings';

const BROTLI = 'br';
const DIFFERENCE = 'dcz';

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

	const dictionary = availableDictionary(
		request.headers.get('accept-encoding'),
		request.headers.get('available-dictionary'),
	);
	const difference = differences.get(dictionary ?? '');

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
