/** One open stream to a service on the phone. */
export type Wire = {
	readable: ReadableStream<Uint8Array>;
	writable: WritableStream<Uint8Array>;
	close: () => unknown;
};

/** Opens a service on the phone by its adb name, such as `tcp:9324` or `exec:logcat -d`. */
export type Dial = (service: string) => Promise<Wire>;

/**
 * Joins byte chunks into one.
 * @param chunks The chunks, in order.
 * @returns Their bytes.
 */
export function joined(chunks: Uint8Array[]): Uint8Array<ArrayBuffer> {
	const whole = new Uint8Array(chunks.reduce((total, chunk) => total + chunk.length, 0));
	let offset = 0;

	for (const chunk of chunks) {
		whole.set(chunk, offset);
		offset += chunk.length;
	}

	return whole;
}

/**
 * Hands every chunk of a stream to a function until the stream ends.
 * @param stream The stream.
 * @param take The function; the next chunk waits for it.
 */
export async function eachChunk(
	stream: ReadableStream<Uint8Array>,
	take: (chunk: Uint8Array) => unknown,
) {
	const reader = stream.getReader();

	for (let next = await reader.read(); !next.done; next = await reader.read()) {
		await take(next.value);
	}
}

/**
 * Reads a stream to its end.
 * @param stream The stream.
 * @returns All its bytes.
 */
export async function readAll(
	stream: ReadableStream<Uint8Array>,
): Promise<Uint8Array<ArrayBuffer>> {
	const chunks: Uint8Array[] = [];

	await eachChunk(stream, (chunk) => chunks.push(chunk));

	return joined(chunks);
}

/**
 * Runs a shell command on the phone.
 * @param dial How to reach the phone.
 * @param command The command line.
 * @returns What it printed.
 */
export async function run(dial: Dial, command: string): Promise<string> {
	const wire = await dial(`exec:${command}`);

	return new TextDecoder().decode(await readAll(wire.readable));
}
