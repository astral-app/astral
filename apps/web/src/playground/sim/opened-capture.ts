import { createSignal } from 'solid-js';

import { capturedScreen, forgetScreen } from '~/playground/engine/preview';

/** The capture name an opened file is loaded under. */
export const OPENED_CAPTURE = 'opened';

const [openedBatches, setOpenedBatches] = createSignal(0);

/**
 * The last batch of the capture opened from a file, or 0 when none is open.
 * @returns The batch count.
 */
export const openedCut = openedBatches;

/**
 * Loads a captured screen from a bug report (`.bin`) into the preview engine in place of any earlier one.
 * @param file The capture file.
 * @returns Its batch count.
 */
export async function openCapture(file: File): Promise<number> {
	const url = URL.createObjectURL(file);

	forgetScreen(OPENED_CAPTURE, url);

	try {
		const loaded = await capturedScreen(OPENED_CAPTURE);

		setOpenedBatches(loaded.batches);

		return loaded.batches;
	} catch (error) {
		setOpenedBatches(0);
		throw error;
	}
}
