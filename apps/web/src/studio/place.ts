import { engine } from '~/studio/engine/engine';

/** A number to write into an element's table, or one edge of its margin (left, top, right, bottom). */
export type Want =
	| { kind: 'number'; field: string; value: number }
	| { kind: 'edge'; edge: number; value: number };
/** The edited source, or why the value cannot be changed from the phone. */
export type PlaceReply = { source: string; offset: number; shared: boolean } | { refused: string };

/**
 * Writes an element's new place or size into the code that makes it, touching only those numbers.
 * @param source The addon's code.
 * @param offset Where the element's table starts, in bytes.
 * @param wants The numbers to write.
 * @returns The edited source, or why it was refused.
 */
export function placeEdit(source: string, offset: number, wants: Want[]): PlaceReply {
	return JSON.parse(
		engine.tool('place_edit', JSON.stringify({ source, offset, wants })),
	) as PlaceReply;
}
