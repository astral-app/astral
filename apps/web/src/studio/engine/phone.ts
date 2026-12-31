import { type RecentFrame, keepRecent } from '~/studio/sim/frame-scrub';
import type { JsonValue } from '~/json';

import { cell } from '~/studio/cell';
import { keepPhoneFile } from '~/studio/sim/phone-files';
import { cancelFrame, requestFrame } from '~/studio/sim/phone-window';

import { compiledEngine } from './compiled-engine';
import type {
	PhoneBoot,
	PhoneEffect,
	PhoneFrame as RawFrame,
	PhoneMessage,
	PhoneRequest,
} from './phone-worker';
import type { ToolName } from './pluto';
import type { PhoenixNode } from './preview';
import type { NetworkName } from './network-profiles';
import type { Input } from './rust/phone-input.gen';
import type { Tools } from './rust/tools.gen';
import { type FrameMailbox, openMailbox, takeFrames } from './frame-mailbox';

export type { PhoneEffect, PhoneFile } from './phone-worker';

/** A node of the phone's screen, with the id presses name it by. */
export type ScreenNode = Omit<PhoenixNode, 'children'> & { id: number; children: ScreenNode[] };

export type PhoneFrame = Omit<RawFrame, 'tree'> & { tree: ScreenNode };

/** What a finger or keyboard did on the phone, or what the studio asks of it. */
export type Happened = Exclude<Input, { kind: 'network' }> | { kind: 'network'; mode: NetworkName };

export type PhoneStart = Omit<PhoneBoot, 'engine'>;

export type DevAnswer = { status: number; body: JsonValue };

type Waiting = { resolve: (value: JsonValue) => void; reject: (error: Error) => void };

const RESTART_AFTER_MS = 8000;
const SAVE_WITHIN_MS = 1000;
const TOUCHES = new Set<Happened['kind']>([
	'tap',
	'hold',
	'row',
	'link',
	'type',
	'submit',
	'slide',
	'touch',
	'dismiss',
	'back',
	'reply',
]);

/** A simulated phone: Discord's screens with astral's real core running in a worker of its own. */
export class SimulatedPhone {
	#frame = cell<PhoneFrame | null>(null);
	#route = cell<string | null>(null);
	#failure = cell<string | null>(null);
	#on = cell(false);
	#past = cell<PhoneFrame | null>(null);
	private worker?: Worker;
	private clock = { offset: 0, skipped: 0 };
	private nextId = 0;
	private pending = new Map<number, Waiting>();
	private effects = new Set<(effect: PhoneEffect) => void>();
	private lines = new Set<(line: string) => void>();
	private watch?: ReturnType<typeof setTimeout>;
	private painting?: number;

	get frame() {
		return this.#frame.get();
	}

	/** Where the phone's screen is, which changes less often than the frame it comes with. */
	get route() {
		return this.#route.get();
	}

	/** The screen of the past being looked at, when one is. */
	get past() {
		return this.#past.get();
	}

	get failure() {
		return this.#failure.get();
	}

	get on() {
		return this.#on.get();
	}

	/**
	 * Turns the phone on, or restarts it when it runs.
	 * @param start Its files, account, server and look.
	 * @returns What core loaded.
	 */
	async start(start: PhoneStart): Promise<JsonValue> {
		const [engine] = await Promise.all([compiledEngine(), this.save()]);

		this.stop();

		const worker = new Worker(new URL('./phone-worker.ts', import.meta.url), {
			type: 'module',
		});

		worker.addEventListener('message', ({ data }: MessageEvent<PhoneMessage>) => {
			if (worker === this.worker) {
				this.receive(data);
			}
		});
		this.worker = worker;
		this.#failure.set(null);
		worker.postMessage({ kind: 'clock', ...this.clock } satisfies PhoneRequest);

		const mailbox = openMailbox();
		const boot: PhoneBoot = {
			...start,
			engine,
			mailbox,
		};

		if (mailbox) {
			this.paintFrom(worker, mailbox, 0);
		}

		try {
			const loaded = await this.ask({ kind: 'boot', boot });

			this.#on.set(true);

			return loaded;
		} catch (error) {
			this.#failure.set(`The phone did not start: ${(error as Error).message}`);
			throw error;
		}
	}

	/**
	 * Keeps what the phone stored, unless it no longer answers.
	 * @param disk Where to keep it from now on, or undefined for the same place.
	 */
	async save(disk?: string) {
		if (this.on) {
			await Promise.race([
				this.ask({ kind: 'save', disk }).catch(() => undefined),
				new Promise((resolve) => setTimeout(resolve, SAVE_WITHIN_MS)),
			]);
		}
	}

	/** Turns the phone off. */
	stop() {
		this.worker?.terminate();
		this.worker = undefined;

		if (this.painting !== undefined) {
			cancelFrame(this.painting);
			this.painting = undefined;
		}

		this.#on.set(false);
		this.#past.set(null);
		this.#recent = [];
		clearTimeout(this.watch);
		this.watch = undefined;

		for (const { reject } of this.pending.values()) {
			reject(new Error('The phone was turned off.'));
		}

		this.pending.clear();
	}

	/**
	 * Tells the phone what a finger, a keyboard or the studio did.
	 * @param happened What happened.
	 * @returns Whether the phone did something with it.
	 */
	happen(happened: Happened): Promise<boolean> {
		if (this.past && TOUCHES.has(happened.kind)) {
			return Promise.resolve(false);
		}

		this.inputs.forEach((listener) => listener(happened));

		const answer =
			happened.kind === 'network'
				? this.ask({ kind: 'network', profile: happened.mode })
				: this.tool('phone_event', happened);

		return answer.then(Boolean).catch(() => false);
	}

	/**
	 * Shows a screen of the past, which takes no touches, while the phone goes on behind it.
	 * @param frame The screen, or null to go back to now.
	 */
	recall(frame: PhoneFrame | null) {
		if (frame !== this.past) {
			this.#past.set(frame);
		}
	}

	/**
	 * Calls one of the phone's engine tools.
	 * @param name The tool.
	 * @param input Its input.
	 * @returns What it answers.
	 */
	tool<Name extends ToolName>(
		name: Name,
		input: Tools[Name]['input'],
	): Promise<Tools[Name]['reply']> {
		return this.ask({ kind: 'tool', name, input }) as Promise<Tools[Name]['reply']>;
	}

	/**
	 * Sends a request to astral's development server on the phone, as `whizzler astral dev` does on a device.
	 * @param method The HTTP method.
	 * @param route The route, such as `/plugin`.
	 * @param body The body.
	 * @returns The answer.
	 */
	dev(method: string, route: string, body: JsonValue = null): Promise<DevAnswer> {
		return this.tool('phone_dev', {
			method,
			route,
			body: body === null ? '' : JSON.stringify(body),
		}) as Promise<DevAnswer>;
	}

	/**
	 * Says the last frame is on screen, so the next may come.
	 */
	drawn() {
		this.worker?.postMessage({ kind: 'drawn' } satisfies PhoneRequest);
	}

	/**
	 * Moves the phone's clocks; time skipped ahead fires the timers that fall due.
	 * @param offset How far the wall clock is from the skipped-ahead time, in milliseconds.
	 * @param skipped How far both clocks have skipped ahead, in milliseconds.
	 */
	setClock(offset: number, skipped: number) {
		this.clock = { offset, skipped };
		this.worker?.postMessage({ kind: 'clock', offset, skipped } satisfies PhoneRequest);
	}

	/**
	 * Hands the phone the signed-in account's session, for requests browsers block.
	 * @param session The session, or null when signed out.
	 */
	signIn(session: string | null) {
		this.worker?.postMessage({ kind: 'session', session } satisfies PhoneRequest);
	}

	/**
	 * Listens to what the phone asks of the studio, such as opening a link.
	 * @param listener Receives each effect.
	 * @returns A function that stops listening.
	 */
	onEffect(listener: (effect: PhoneEffect) => void): () => void {
		this.effects.add(listener);

		return () => this.effects.delete(listener);
	}

	/**
	 * Listens to the lines the engine prints.
	 * @param listener Receives each line.
	 * @returns A function that stops listening.
	 */
	onLine(listener: (line: string) => void): () => void {
		this.lines.add(listener);

		return () => this.lines.delete(listener);
	}

	private ask(
		request:
			| Omit<Extract<PhoneRequest, { kind: 'boot' }>, 'id'>
			| Omit<Extract<PhoneRequest, { kind: 'tool' }>, 'id'>
			| Omit<Extract<PhoneRequest, { kind: 'network' }>, 'id'>
			| Omit<Extract<PhoneRequest, { kind: 'save' }>, 'id'>,
	): Promise<JsonValue> {
		const { worker } = this;

		if (!worker) {
			return Promise.reject(new Error('The phone is off.'));
		}

		const id = ++this.nextId;

		this.watch ??= setTimeout(() => this.hung(), RESTART_AFTER_MS);

		return new Promise((resolve, reject) => {
			const message: PhoneRequest = { ...request, id };

			this.pending.set(id, { resolve, reject });
			worker.postMessage(message);
		});
	}

	private hung() {
		this.watch = undefined;

		if (this.on && this.pending.size > 0) {
			this.stop();
			this.#failure.set(
				'The phone stopped answering, so it was turned off. Look for a loop that never ends, then restart it.',
			);
		}
	}

	private paintFrom(worker: Worker, mailbox: FrameMailbox, seen: number) {
		this.painting = requestFrame(() => {
			if (worker !== this.worker) {
				return;
			}

			const taken = takeFrames(mailbox, seen);

			if (taken) {
				this.receive({ event: 'frames', frames: taken.frames });
			}

			this.paintFrom(worker, mailbox, taken?.sequence ?? seen);
		});
	}

	private receive(message: PhoneMessage) {
		if (!('event' in message)) {
			const waiting = this.pending.get(message.id);

			this.pending.delete(message.id);
			clearTimeout(this.watch);
			this.watch = undefined;

			if ('error' in message) {
				waiting?.reject(new Error(message.error));
			} else {
				waiting?.resolve(message.value);
			}

			return;
		}

		switch (message.event) {
			case 'frames':
				for (const frame of message.frames) {
					this.#recent = keepRecent(this.#recent, {
						at: performance.now(),
						frame: frame as unknown as PhoneFrame,
					});
					this.#frame.set(frame as unknown as PhoneFrame);
					this.#route.set(frame.route ?? null);
					this.frames.forEach((show) => show(frame as unknown as PhoneFrame));
				}

				break;
			case 'effects':
				for (const effect of message.effects) {
					this.effects.forEach((listener) => listener(effect));
				}

				break;
			case 'files':
				for (const { path, data } of message.files) {
					keepPhoneFile(path, URL.createObjectURL(data));
				}

				break;
			case 'line':
				this.lines.forEach((listener) => listener(message.line));

				break;
			case 'stopped':
				this.stop();
				this.#failure.set(
					`The phone crashed (${message.reason}). It starts again with your next change, or restart it now.`,
				);
		}
	}

	private frames = new Set<(frame: PhoneFrame) => void>();
	#recent: RecentFrame[] = [];

	/** @returns The frames drawn in the last ten seconds, oldest first, with when each arrived. */
	recentFrames(): RecentFrame[] {
		return [...this.#recent];
	}
	private inputs = new Set<(happened: Happened) => void>();

	/**
	 * Listens to everything the renderer tells the phone: touches, typing and the studio's own asks.
	 * @param listener Receives each input.
	 * @returns A function that stops listening.
	 */
	onInput(listener: (happened: Happened) => void): () => void {
		this.inputs.add(listener);

		return () => this.inputs.delete(listener);
	}

	/**
	 * Listens to every frame the phone draws, including ones replaced at once.
	 * @param listener Receives each frame.
	 * @returns A function that stops listening.
	 */
	onFrame(listener: (frame: PhoneFrame) => void): () => void {
		this.frames.add(listener);

		return () => this.frames.delete(listener);
	}
}
