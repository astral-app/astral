import { engine } from '~/studio/engine/engine';
import type * as rust from '~/studio/engine/rust/lint-place.gen';
import type * as studio from '~/studio/engine/rust/studio.gen';

/** A number to write into an element's table, or one edge of its margin (left, top, right, bottom). */
export type Want = rust.Want;
/** The edited source, or why the value cannot be changed from the phone. */
export type PlaceReply = studio.PlaceReply;

/**
 * Writes an element's new place or size into the code that makes it, touching only those numbers.
 * @param source The addon's code.
 * @param offset Where the element's table starts, in bytes.
 * @param wants The numbers to write.
 * @returns The edited source, or why it was refused.
 */
export function placeEdit(source: string, offset: number, wants: Want[]): PlaceReply {
	return engine.tool('place_edit', { source, offset, wants });
}
