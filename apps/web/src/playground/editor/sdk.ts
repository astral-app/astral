/**
 * Drops doc comments and blank lines from astral.lua, so the harness stays small.
 * @param text The SDK text.
 * @returns The stripped text.
 */
export function stripDocs(text: string): string {
	return text
		.split('\n')
		.filter((line) => !/^\s*(---.*)?$/.test(line))
		.join('\n');
}
