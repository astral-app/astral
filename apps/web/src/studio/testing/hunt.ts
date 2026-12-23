import type { SimulatedPhone } from '~/studio/engine/phone';
import type { JsonObject, JsonValue } from '~/json';

/** One thing the bug finder did to the addon. */
export type Deed =
	| { kind: 'gateway'; event: JsonObject }
	| { kind: 'say'; text: string }
	| { kind: 'setting'; key: string; value: JsonValue; free: boolean }
	| { kind: 'timer'; nth: number }
	| { kind: 'system'; event: string }
	| { kind: 'link'; url: string }
	| { kind: 'sent'; op: number; data: JsonValue }
	| { kind: 'shown'; id: string; element: string }
	| { kind: 'open'; route: string }
	| { kind: 'press'; label: string; after: number; hold: boolean }
	| { kind: 'restart' };

export type Crash = {
	failure: { stage: string; message: string; chunk: string; line: number | null };
	deeds: Deed[];
	trial: number;
};

export type MissedWay = {
	chunk: string;
	line: number;
	text: string;
	side: boolean;
	compared: [JsonValue, JsonValue][];
};

export type HuntReport = {
	trials: number;
	ways: number;
	taken: number;
	missed: MissedWay[];
	crashes: Crash[];
	unrepeated: number;
};

type Tools = Pick<SimulatedPhone, 'tool'>;

const BATCH_MS = 250;
const MOST_AT_ONCE = 200;
const VOICE_STATE = 4;

/**
 * Tries things on an addon until told to stop.
 * @param phone A phone nobody is using, with the addon on it.
 * @param plugin The addon's id.
 * @param seed Chooses what is tried; the same seed tries the same things.
 * @param report Receives the state of the hunt after every batch and answers whether to go on.
 */
export async function hunt(
	phone: Tools,
	plugin: string,
	seed: number,
	report: (report: HuntReport) => boolean,
) {
	let goOn = report(
		await phone.tool<HuntReport>('phone_hunt', { command: 'begin', plugin, seed }),
	);

	let trials = 1;

	while (goOn) {
		const begun = performance.now();
		const found = await phone.tool<HuntReport>('phone_hunt', { command: 'step', trials });
		const each = (performance.now() - begun) / trials;

		trials = Math.max(1, Math.min(MOST_AT_ONCE, trials * 2, Math.floor(BATCH_MS / each)));
		goOn = report(found);
	}
}

function eventDetail(event: JsonObject): string {
	const data = event.d as JsonObject | undefined;
	const content = data?.content;

	return typeof content === 'string' ? ` with ${JSON.stringify(content)}` : '';
}

/**
 * Says what a step does.
 * @param deed The step.
 * @returns A short sentence.
 */
export function describeDeed(deed: Deed): string {
	switch (deed.kind) {
		case 'gateway':
			return `Discord sends ${String(deed.event.t)}${eventDetail(deed.event)}`;
		case 'say':
			return `Send ${JSON.stringify(deed.text)}`;
		case 'setting':
			return `Set ${deed.key} to ${JSON.stringify(deed.value)}`;
		case 'timer':
			return `Timer ${deed.nth + 1} fires`;
		case 'system':
			return `The phone reports ${deed.event}`;
		case 'link':
			return `Open the link ${deed.url}`;
		case 'sent':
			return deed.op === VOICE_STATE
				? 'Join, call or leave a voice channel'
				: `Discord sends op ${deed.op}`;
		case 'shown':
			return `Discord shows ${deed.id}`;
		case 'open':
			return `Open ${deed.route}`;
		case 'press':
			return `${deed.hold ? 'Hold' : 'Tap'} ${deed.label || 'an unnamed control'}`;
		case 'restart':
			return 'The addon restarts';
	}
}
