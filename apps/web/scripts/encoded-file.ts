const BROTLI = 'br';

/**
 * Whether a request takes Brotli.
 * @param accepted Its `accept-encoding` header.
 * @returns True when Brotli is listed and not refused.
 */
export function takesBrotli(accepted: string | null): boolean {
	return (accepted ?? '').split(',').some((entry) => {
		const [name = '', ...parameters] = entry.split(';').map((part) => part.trim());

		return (
			name.toLowerCase() === BROTLI &&
			!parameters.some((parameter) => /^q=0(?:\.0*)?$/i.test(parameter))
		);
	});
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
