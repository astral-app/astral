const encoder = new TextEncoder();
const NEWLINE = 10;
const LINE = /:(\d+)$/;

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

/**
 * Finds the line a call recorded where it came from.
 * @param call The call, such as `ui.animate studio.badge:12`.
 * @returns The line, from 1, or undefined when it names none.
 */
export function lineOfCall(call: string): number | undefined {
	const [, line] = LINE.exec(call) ?? [];

	return line === undefined ? undefined : Number(line);
}
