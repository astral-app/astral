import { createSignal } from 'solid-js';

import table from './colour-vision.toml';

const CHANNELS = 3;

export type ColourVision = 'protanopia' | 'deuteranopia' | 'tritanopia' | 'achromatopsia';

const kinds: Record<ColourVision, { label: string; matrix: number[] }> = table;

export const COLOUR_VISION_FILTER = 'pg-colour-vision';

export const COLOUR_VISIONS = Object.entries(kinds).map(([id, kind]) => ({
	id: id as ColourVision,
	label: kind.label,
}));

const [colourVision, setColourVision] = createSignal<ColourVision | ''>('');

export {
	/** The colour-vision difference the phone is seen with, empty for normal vision. */
	colourVision,
	/** Sets the colour-vision difference the phone is seen with. */
	setColourVision,
};

/**
 * The values an SVG colour matrix needs to show a colour-vision difference, leaving transparency alone.
 * @param kind The colour-vision difference.
 * @returns Four rows of five numbers.
 */
export function matrixValues(kind: ColourVision): number[] {
	const { matrix } = kinds[kind];
	const colours = [0, 1, 2].flatMap((row) => [
		...matrix.slice(row * CHANNELS, (row + 1) * CHANNELS),
		0,
		0,
	]);

	return [...colours, 0, 0, 0, 1, 0];
}
