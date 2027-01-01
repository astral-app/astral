import { createEffect, createSignal, onCleanup } from 'solid-js';

import type { SimulatedPhone } from '~/studio/engine/phone';
import type { Problem } from '~/studio/engine/tools';
import type { Session } from '~/studio/session';

import { type Attempt, type Crash, hunt } from './hunt';
import { type Learned, keepLearned, learnedAbout, withFailed } from './learned-steps';
import { Pressure } from './pressure';
import { ruleFiles } from './test-files';

const QUIET_KEY = 'astral.studio.quiet-hunt';
const SETTLED_MS = 3000;
const LONGEST_MS = 120_000;
const LONGEST_UNKNOWN_POWER_MS = 30_000;
const FEW_CORES = 4;
const LITTLE_MEMORY_GB = 4;
const LARGEST_SEED = 1_000_000;

type Battery = EventTarget & { charging: boolean };

type Hardware = {
	hardwareConcurrency: number;
	deviceMemory?: number;
	getBattery?: () => Promise<Battery>;
};

/**
 * Decides whether a device has room for a second phone that nobody asked for.
 * @param hardware What the browser tells about it.
 * @param isTouch Whether it is mainly used by touch.
 * @returns False on phones, tablets and small computers.
 */
export function hasRoom(hardware: Hardware, isTouch: boolean): boolean {
	return (
		!isTouch &&
		hardware.hardwareConcurrency > FEW_CORES &&
		(hardware.deviceMemory ?? Infinity) > LITTLE_MEMORY_GB
	);
}

/**
 * Tells how long a quiet hunt may last.
 * @param charging Whether the device is plugged in, or undefined when the browser does not tell.
 * @returns The time in milliseconds, 0 on battery.
 */
export function longestHunt(charging: boolean | undefined): number {
	if (charging === undefined) {
		return LONGEST_UNKNOWN_POWER_MS;
	}

	return charging ? LONGEST_MS : 0;
}

/**
 * Marks the lines of main.lua where the bug finder saw the addon fail.
 * @param crashes What it found.
 * @param plugin The addon's id, which names main.lua in errors.
 * @returns A quiet note for each line.
 */
export function bugMarks(crashes: Crash[], plugin: string): Problem[] {
	return crashes.flatMap(({ failure }) =>
		failure.line === null || failure.chunk !== plugin
			? []
			: [
					{
						line: failure.line,
						severity: 'info' as const,
						message: `The bug finder made this fail: ${failure.message.split('\n')[0]}. The steps are in the Tests tab.`,
					},
				],
	);
}

function readChoice(): boolean {
	try {
		const stored = localStorage.getItem(QUIET_KEY);

		if (stored !== null) {
			return stored === 'on';
		}
	} catch {
		return false;
	}

	return hasRoom(navigator as Hardware, matchMedia('(pointer: coarse)').matches);
}

const [isOn, setIsOn] = createSignal(readChoice());
const [crashes, setCrashes] = createSignal<Crash[]>([]);

/** @returns Whether the bug finder works by itself after edits. */
export function huntsQuietly(): boolean {
	return isOn();
}

/** @returns What it found by itself in the addon as it is now. */
export function quietCrashes(): Crash[] {
	return crashes();
}

/**
 * Turns the quiet bug finder on or off, remembered across visits.
 * @param on Whether it may work after edits.
 */
export function setHuntsQuietly(on: boolean) {
	setIsOn(on);

	try {
		localStorage.setItem(QUIET_KEY, on ? 'on' : 'off');
	} catch {
		return;
	}
}

function idle(): Promise<void> {
	return new Promise((resolve) =>
		'requestIdleCallback' in window
			? requestIdleCallback(() => resolve(), { timeout: SETTLED_MS })
			: setTimeout(resolve, 0),
	);
}

async function battery(): Promise<Battery | undefined> {
	return (navigator as Hardware).getBattery?.().catch(() => undefined);
}

/** One phone that nobody sees, and the hunt on it. */
class QuietHunt {
	#phone: SimulatedPhone | undefined;
	#isOver = false;
	readonly #pressure = new Pressure();

	constructor(private readonly session: Session) {}

	stop() {
		this.#isOver = true;
		this.#pressure.stop();
		this.#phone?.stop();
	}

	async run() {
		const power = await battery();
		const length = longestHunt(power?.charging);

		if (length === 0 || this.#isOver) {
			return;
		}

		const unplugged = () => power?.charging === false && this.stop();

		power?.addEventListener('chargingchange', unplugged);

		try {
			await this.#hunt(length);
		} finally {
			power?.removeEventListener('chargingchange', unplugged);
			this.stop();
		}
	}

	async #hunt(length: number) {
		await this.#pressure.eased();

		if (this.#isOver) {
			return;
		}

		const { phone, plugin } = await this.session.control.spare();

		this.#phone = phone;

		if (this.#isOver) {
			phone.stop();

			return;
		}

		const before = learnedAbout(plugin);
		const ends = performance.now() + length;
		let ways = 0;

		await hunt(
			phone,
			plugin,
			Math.floor(Math.random() * LARGEST_SEED),
			async (report) => {
				if (this.#isOver) {
					return false;
				}

				const failsMore = report.crashes.length !== crashes().length;

				if (failsMore) {
					setCrashes(report.crashes);
					this.session.markBugs(bugMarks(report.crashes, plugin));
				}

				if (failsMore || report.taken > ways) {
					ways = report.taken;
					await this.#keep(phone, plugin, before);
				}

				await this.#pressure.eased();
				await idle();

				return !this.#isOver && performance.now() < ends;
			},
			{
				known: [...before.failed, ...before.useful],
				tests: ruleFiles(this.session.files),
			},
		);
	}

	async #keep(phone: SimulatedPhone, plugin: string, before: Learned) {
		const useful = (await phone.tool('phone_hunt', { command: 'learned' })) as Attempt[];
		const failed = crashes().map(({ attempt }) => attempt);

		keepLearned(plugin, { useful, failed: withFailed(failed, before.failed) });
	}
}

/**
 * Lets the bug finder work on a phone nobody sees whenever the author stops typing, until they type again, leave the
 * tab or turn it off.
 * @param session The addon being written.
 */
export function huntAfterEdits(session: Session) {
	let current: QuietHunt | undefined;
	let waiting: ReturnType<typeof setTimeout> | undefined;
	let known: [addon: string, written: string] | undefined;

	function stop() {
		clearTimeout(waiting);
		current?.stop();
		current = undefined;
	}

	function start() {
		const isBroken = session.problems.some(({ severity }) => severity === 'error');

		if (!isOn() || document.hidden || !session.control.phone.on || isBroken) {
			return;
		}

		current = new QuietHunt(session);
		void current.run().catch(() => undefined);
	}

	createEffect(
		() => [session.control.addonId, JSON.stringify(session.folder), isOn()] as const,
		([addon, written, on]) => {
			const isChanged = known?.[1] !== written;
			const isEdited = isChanged && known?.[0] === addon;

			known = [addon, written];
			stop();

			if (isChanged) {
				setCrashes([]);
				session.markBugs([]);
			}

			if (on && isEdited) {
				waiting = setTimeout(start, SETTLED_MS);
			}
		},
	);

	const leave = () => document.hidden && stop();

	document.addEventListener('visibilitychange', leave);
	onCleanup(() => {
		document.removeEventListener('visibilitychange', leave);
		stop();
	});
}
