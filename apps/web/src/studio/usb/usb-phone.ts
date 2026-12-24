import { answerFrom, type PhoneLink } from '../phone-channel';
import type { Apk } from './apks';
import { crashesIn, DISCORD, exitsIn, type Crash, type Exit } from './crash-log';
import { install } from './install';
import { pairingCode, sendJob } from './usb-http';
import { run, type Dial } from './wire';

/** What the phone wrote down about Discord and astral. */
export type PhoneLogs = { crashes: Crash[]; exits: Exit[]; astral: string };

type Connected = { name: string; dial: Dial; gone: Promise<void>; close: () => unknown };

const ASTRAL_LINES = 400;

function sizeIn(answer: string): [number, number] | undefined {
	const found = [...answer.matchAll(/size: (\d+)x(\d+)/g)].at(-1);

	return found && [Number(found[1]), Number(found[2])];
}

/** An Android phone connected by cable, reached through adb in the browser. */
export class UsbPhone implements PhoneLink {
	/** The code Developer mode shows, which astral wants before it takes a request. */
	pairing = '';
	readonly name: string;
	/** Settles when the phone is unplugged or closed. */
	readonly gone: Promise<void>;
	private connected = true;

	constructor(private readonly phone: Connected) {
		this.name = phone.name;
		this.gone = phone.gone
			.catch(() => undefined)
			.then(() => {
				this.connected = false;
			});
	}

	get open(): boolean {
		return this.connected && this.pairing !== '';
	}

	/** How to open a service on the phone. */
	get dial(): Dial {
		return this.phone.dial;
	}

	/**
	 * Uses a pairing code once astral accepts it.
	 * @param typed What the person typed.
	 */
	async pair(typed: string) {
		const code = pairingCode(typed);
		const { status, body } = await sendJob(
			this.dial,
			{ method: 'GET', route: '/status' },
			code,
		);

		if (status !== 200) {
			throw new Error((JSON.parse(body) as { error?: string }).error ?? body);
		}

		this.pairing = code;
	}

	/**
	 * Answers a request the studio makes of the device bridge through the cable instead.
	 * @param path The bridge path.
	 * @param init The request.
	 * @returns A response shaped like the bridge's.
	 */
	fetch(path: string, init: RequestInit = {}): Promise<Response> {
		return answerFrom(path, init, (job) => sendJob(this.dial, job, this.pairing));
	}

	/**
	 * Installs an app from its APKs.
	 * @param apks The APKs.
	 * @param progress Called with the share sent so far, from 0 to 1.
	 */
	install(apks: Apk[], progress: (share: number) => void): Promise<void> {
		return install(this.dial, apks, progress);
	}

	/**
	 * Reads Discord's crashes and astral's log. It works while Discord is closed.
	 * @returns What the phone wrote down.
	 */
	async logs(): Promise<PhoneLogs> {
		const crashes = await run(this.dial, 'logcat -b crash -d -v threadtime');
		const exits = await run(this.dial, `dumpsys activity exit-info ${DISCORD}`);
		const astral = await run(this.dial, `logcat -d -v time -t ${ASTRAL_LINES} -s 'astral:*'`);

		return { crashes: crashesIn(crashes), exits: exitsIn(exits), astral: astral.trim() };
	}

	/** Opens Discord. */
	async openDiscord() {
		await run(this.dial, `monkey -p ${DISCORD} -c android.intent.category.LAUNCHER 1`);
	}

	/**
	 * Taps the phone, in the direction it is held.
	 * @param x The point as a share of the shown picture's width.
	 * @param y The point as a share of the shown picture's height.
	 * @param isWide Whether the picture is wider than high.
	 */
	async tap(x: number, y: number, isWide: boolean) {
		const size = sizeIn(await run(this.dial, 'wm size'));

		if (size) {
			const [short, long] = size.toSorted((left, right) => left - right) as [number, number];
			const [width, height] = isWide ? [long, short] : [short, long];

			await run(this.dial, `input tap ${Math.round(x * width)} ${Math.round(y * height)}`);
		}
	}

	/** Presses Android's Back. */
	async back() {
		await run(this.dial, 'input keyevent KEYCODE_BACK');
	}

	/** Lets go of the phone. */
	close() {
		this.connected = false;
		void this.phone.close();
	}
}
