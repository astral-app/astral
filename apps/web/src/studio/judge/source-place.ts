const encoder = new TextEncoder();
const NEWLINE = 10;

/**
 * Finds the line a byte of a source is on.
 * @param source The source.
 * @param offset The byte, from the start.
 * @returns The line, from 1.
 */
export function lineOfByte(source: string, offset: number): number {
	return encoder
		.encode(source)
		.subarray(0, offset)
		.reduce((line, byte) => line + Number(byte === NEWLINE), 1);
}
