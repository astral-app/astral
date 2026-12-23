import type { JsonObject } from '~/json';

/** A function the plugin gives to astral, by where its source stands. */
export type Callback = { at: number; line: number; call: string; subject: string };

/** What a second phone does to get to a moment, and what it can't. */
export type Replay = { deeds: JsonObject[]; ends_there: boolean; missed: string[] };

export type Compared = { text: string; left: string; right: string };

/** Where runs of a callback ended. */
export type Stop = {
	times: number;
	line: number | null;
	text: string;
	side: boolean;
	compared: Compared[];
	returned: number | null;
};

/** How far a callback got when something happened. */
export type Silence =
	| { kind: 'failed'; message: string }
	| { kind: 'unregistered'; function: number | null; stop: Stop | null }
	| { kind: 'unheard'; event: string; types: string[]; heard: string[]; before: number }
	| {
			kind: 'unmatched';
			prefix: string;
			wanted: string;
			found: string[];
			nearest: string | null;
	  }
	| { kind: 'idle'; before: number }
	| {
			kind: 'ran';
			times: number;
			stops: Stop[];
			calls: Record<string, number>;
			error: string | null;
	  };

export type Explained = { silence: Silence; missed: string[] };

/** A sentence of an explanation, and the line it is about. */
export type Told = { text: string; line?: number };

const GATEWAY = 'gateway';

function times(count: number): string {
	return count === 1 ? 'once' : `${count} times`;
}

function condition(stop: Stop): string {
	const values = stop.compared.map(({ text, left, right }) =>
		text === stop.text ? `${left} and ${right}` : `${text}: ${left} and ${right}`,
	);
	const compared = values.length > 0 ? ` (it compared ${values.join('; ')})` : '';

	return `${stop.text} was ${String(stop.side)}${compared}`;
}

function stopText(stop: Stop, runs: number, failed: boolean): Told {
	const share = runs > 1 ? `${stop.times} of ${runs} times: ` : '';

	if (stop.line === null) {
		return stop.returned === null
			? {
					text: `${share}It ${failed ? 'stopped' : 'ran to its end'} without checking a condition.`,
				}
			: {
					text: `${share}It returned on line ${stop.returned} without checking a condition.`,
					line: stop.returned,
				};
	}

	const wentOn = failed ? 'and it went on' : 'and it went on to its end';
	const after = stop.returned === null ? wentOn : `and it returned on line ${stop.returned}`;

	return { text: `${share}On line ${stop.line}, ${condition(stop)}, ${after}.`, line: stop.line };
}

function failure(error: string): Told {
	const line = Number(/^[^:]+:(\d+):/.exec(error)?.[1]);

	return { text: `It failed: ${error}`, line: line || undefined };
}

function unregistered(line: number | null, stop: Stop | null): Told[] {
	const told: Told[] = [{ text: 'The line that registers it was never reached.' }];

	if (line !== null) {
		told.push({ text: `Nothing called the function on line ${line} around it.`, line });
	} else if (stop?.line) {
		told.push({ text: `On line ${stop.line}, ${condition(stop)}.`, line: stop.line });
	} else if (stop?.returned) {
		told.push({ text: `The code returned on line ${stop.returned}.`, line: stop.returned });
	}

	return told;
}

function earlier(before: number): Told[] {
	return before > 0 ? [{ text: `Before this moment it ran ${times(before)}.` }] : [];
}

function unheard(silence: Extract<Silence, { kind: 'unheard' }>): Told[] {
	const { event, types, heard, before } = silence;
	const waits = types.length > 0 ? types.join(', ') : event;
	const told: Told[] = [{ text: `It waits for ${waits}, which did not reach it.` }];

	if (event === GATEWAY) {
		told.push({
			text:
				heard.length > 0
					? `Discord sent ${heard.join(', ')}.`
					: 'Discord sent no gateway event.',
		});
	}

	return [...told, ...earlier(before)];
}

function unmatched(silence: Extract<Silence, { kind: 'unmatched' }>): Told[] {
	const { prefix, wanted, found, nearest } = silence;

	if (found.length > 0) {
		return [
			{
				text: `Elements whose id starts with ${prefix} are on screen, but they are ${found.join(', ')}, not ${wanted}.`,
			},
		];
	}

	return [
		{ text: `Nothing on screen has an id that starts with ${prefix}.` },
		...(nearest ? [{ text: `The closest id on screen is ${nearest}.` }] : []),
	];
}

function ran(silence: Extract<Silence, { kind: 'ran' }>): Told[] {
	const calls = Object.entries(silence.calls).map(([path, count]) =>
		count > 1 ? `${path} (${count} times)` : path,
	);

	return [
		{ text: `It ran ${times(silence.times)}.` },
		...(silence.error ? [failure(silence.error)] : []),
		...silence.stops.map((stop) => stopText(stop, silence.times, silence.error !== null)),
		{
			text:
				calls.length > 0
					? `The addon called ${calls.join(', ')}.`
					: 'The addon called nothing in astral.',
		},
	];
}

/**
 * Says in plain words why a callback did nothing.
 * @param silence How far the callback got.
 * @returns The sentences, the most telling first.
 */
export function silenceText(silence: Silence): Told[] {
	switch (silence.kind) {
		case 'failed':
			return [{ text: `The addon does not run: ${silence.message}` }];
		case 'unregistered':
			return unregistered(silence.function, silence.stop);
		case 'unheard':
			return unheard(silence);
		case 'unmatched':
			return unmatched(silence);
		case 'idle':
			return [
				{ text: 'It is registered, but nothing called it at this moment.' },
				...earlier(silence.before),
			];
		case 'ran':
			return ran(silence);
	}
}
