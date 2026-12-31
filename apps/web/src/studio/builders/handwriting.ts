import { engine } from '~/studio/engine/engine';
import type { Drawing } from '~/studio/engine/rust/handwriting-drawing.gen';
import { fromBase64, toBase64 } from '~/studio/workspace/base64';

import { packedFile } from './icon-pack';
import type { FaceName, FontFile, FontPack } from './font-pack';

export type { Drawing };

export type Stroke = number[];

/** The letters somebody is asked for, the most used in chat first. */
export const LETTERS = [
	...'abcdefghijklmnopqrstuvwxyz',
	...'ABCDEFGHIJKLMNOPQRSTUVWXYZ',
	...'0123456789',
	...'.,!?\'"-:',
];

/** The part of a letter that the pad shows, in units of the font: y goes up from the line. */
export const PAD = { width: 1000, top: 950, bottom: -250 };

/** The lines on the pad that letters are drawn against. */
export const GUIDES = [
	{ y: 700, label: 'capitals' },
	{ y: 500, label: 'small letters' },
	{ y: 0, label: 'line' },
];

const STARTING_PEN = 70;
const STARTING_BOLD = 60;

/**
 * A drawing with no letters.
 * @returns A fresh drawing.
 */
export function emptyDrawing(): Drawing {
	return { pen: STARTING_PEN, bold: STARTING_BOLD, letters: {} };
}

/**
 * Whether a letter was drawn.
 * @param drawing The drawing.
 * @param letter The letter.
 * @returns False for a skipped letter.
 */
export function isDrawn(drawing: Drawing, letter: string): boolean {
	return (drawing.letters[letter]?.length ?? 0) > 0;
}

/**
 * The next letter that is still missing, looking on from this one and then from the start.
 * @param drawing The drawing.
 * @param letter The letter to start after.
 * @returns The letter, or undefined when all are drawn.
 */
export function nextMissing(drawing: Drawing, letter: string): string | undefined {
	const index = LETTERS.indexOf(letter);

	return [...LETTERS.slice(index + 1), ...LETTERS.slice(0, index)].find(
		(other) => !isDrawn(drawing, other),
	);
}

/**
 * Turns a place on the pad into units of the font.
 * @param x How far across the pad, from 0 to 1.
 * @param y How far down the pad, from 0 to 1.
 * @returns The place, kept inside the pad.
 */
export function unitsAt(x: number, y: number): [x: number, y: number] {
	const inside = (value: number) => Math.min(1, Math.max(0, value));

	return [
		Math.round(inside(x) * PAD.width),
		Math.round(PAD.top - inside(y) * (PAD.top - PAD.bottom)),
	];
}

/**
 * The drawing kept in the pack's regular font.
 * @param pack The font pack.
 * @returns The drawing, or undefined when the font was not made here.
 */
export function drawingIn(pack: FontPack): Drawing | undefined {
	const file = pack.faces.normal.file;

	return file ? (engine.tool('handwriting_read', toBase64(file.bytes)) ?? undefined) : undefined;
}

/**
 * Builds a font for every weight of the drawing.
 * @param name The pack's name, which the fonts take.
 * @param drawing The drawing.
 * @returns A file for each face it sets. Throws when a letter can't become a shape.
 */
export function handwritingFonts(name: string, drawing: Drawing): Map<FaceName, FontFile> {
	const fonts = engine.tool('handwriting_fonts', { name, drawing });

	return new Map(
		fonts.map(({ face, file }) => {
			const fileName = `${face}.ttf`;

			return [
				face as FaceName,
				{ ...packedFile(fileName, fromBase64(file)), name: fileName },
			];
		}),
	);
}
