/** The app astral runs in. */
export const DISCORD = 'com.discord';

/** One crash the phone wrote down. */
export type Crash = { time: string; title: string; text: string };

/** Why Android says Discord last stopped. */
export type Exit = { time: string; reason: string };

type Line = { time: string; process: string; tag: string; text: string };

const LINE = /^(\d\d-\d\d \d\d:\d\d:\d\d\.\d+)\s+(\d+)\s+\d+\s+[A-Z]\s+(.*?)\s*: ?(.*)$/;
const JAVA_START = 'FATAL EXCEPTION';
const NATIVE_START = '*** *** ***';
const SIGNAL = /signal \d+ \(\w+\).*/;

function lineOf(text: string): Line | undefined {
	const found = LINE.exec(text);

	return found
		? {
				time: found[1] ?? '',
				process: found[2] ?? '',
				tag: found[3] ?? '',
				text: found[4] ?? '',
			}
		: undefined;
}

function starts({ text }: Line): boolean {
	return text.startsWith(JAVA_START) || text.startsWith(NATIVE_START);
}

function continues(lines: Line[], line: Line): boolean {
	const first = lines[0];

	return first !== undefined && first.process === line.process && first.tag === line.tag;
}

function isDiscords(lines: Line[]): boolean {
	return lines.some(
		({ text }) =>
			text.startsWith(`Process: ${DISCORD},`) || text.includes(`>>> ${DISCORD} <<<`),
	);
}

function titleOf(lines: Line[]): string {
	const signal = lines.map(({ text }) => SIGNAL.exec(text)?.[0]).find(Boolean);
	const cause = lines.findIndex(({ text }) => text.startsWith('Process: '));

	return signal ?? lines[cause + 1]?.text ?? 'Discord crashed';
}

/**
 * Finds Discord's crashes in what `logcat -b crash -v threadtime` prints.
 * @param log The log.
 * @returns The crashes, newest first.
 */
export function crashesIn(log: string): Crash[] {
	const blocks: Line[][] = [];

	for (const line of log.split('\n').map((text) => lineOf(text.trimEnd()))) {
		const open = blocks.at(-1);

		if (!line) {
			continue;
		}

		if (starts(line)) {
			blocks.push([line]);
		} else if (open && continues(open, line)) {
			open.push(line);
		}
	}

	return blocks
		.filter(isDiscords)
		.map((lines) => ({
			time: lines[0]?.time ?? '',
			title: titleOf(lines),
			text: lines.map(({ text }) => text).join('\n'),
		}))
		.reverse();
}

/**
 * Reads why Discord stopped from what `dumpsys activity exit-info` prints, on Android 11 and newer.
 * @param dump The dump.
 * @returns The last times Discord stopped, newest first.
 */
export function exitsIn(dump: string): Exit[] {
	return dump.split('ApplicationExitInfo #').flatMap((entry) => {
		const time = /timestamp=(\S+ \S+)/.exec(entry)?.[1];
		const reason = /\breason=\d+ \((.+?)\)(?:\s|$)/.exec(entry)?.[1];
		const detail = /\bdescription=(.*?)(?: state=|\n|$)/.exec(entry)?.[1];

		return time && reason
			? [
					{
						time,
						reason: detail && detail !== 'null' ? `${reason}: ${detail}` : reason,
					},
				]
			: [];
	});
}
