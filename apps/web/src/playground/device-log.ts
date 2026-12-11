export type DeviceLogEntry = { id: number; line: string };
export type PhoneLine = { id: number; text: string; source?: number };

const MAX_LINES = 500;

function escaped(text: string): string {
	return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * Whether a device log line came from the plugin `id`: its own logs and errors, or a Lua error naming its chunk.
 * @param line The device log line.
 * @param id The plugin identifier.
 * @returns True when the line belongs to the plugin.
 */
export function belongsTo(line: string, id: string): boolean {
	return line.startsWith(`${id}:`) || line.startsWith(`${id} `) || line.includes(`${id}:`);
}

/**
 * The main.lua line a device log line points at, from Lua's `<id>:<line>:` error prefix.
 * @param line The device log line.
 * @param id The plugin identifier.
 * @returns The source line, if the line names one.
 */
export function sourceLine(line: string, id: string): number | undefined {
	const found = new RegExp(`(?:^|[\\s"'(])${escaped(id)}:(\\d+):`).exec(line);

	return found ? Number(found[1]) : undefined;
}

/**
 * Appends the plugin's lines from a batch of device log entries, keeping the newest lines.
 * @param kept The lines shown so far.
 * @param entries The new device log entries.
 * @param id The plugin identifier.
 * @returns The lines to show.
 */
export function appendPluginLines(
	kept: PhoneLine[],
	entries: DeviceLogEntry[],
	id: string,
): PhoneLine[] {
	const added = entries
		.filter((entry) => belongsTo(entry.line, id))
		.map((entry) => ({ id: entry.id, text: entry.line, source: sourceLine(entry.line, id) }));

	return [...kept, ...added].slice(-MAX_LINES);
}
