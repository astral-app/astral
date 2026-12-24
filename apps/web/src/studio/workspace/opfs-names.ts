/** The lock that keeps a page from reading a file while another one writes it. */
export const STORE_LOCK = 'astral.studio.store';

/**
 * Names the copy that is written before the file itself, so one of the two is always whole.
 * @param name The file's name.
 * @returns The copy's name.
 */
export function spareName(name: string): string {
	return `${name}.new`;
}

/**
 * Tells whether a saved file was written to its end.
 * @param text The file's text, or undefined when there is no file.
 * @returns True when it is complete JSON.
 */
export function isWhole(text: string | undefined): boolean {
	if (text === undefined) {
		return false;
	}

	try {
		JSON.parse(text);

		return true;
	} catch {
		return false;
	}
}
