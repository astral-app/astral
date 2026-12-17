import { createSignal, flush } from 'solid-js';

import type { Session } from '~/playground/session';

export type TraceLocal = { name: string; value: string };

export type TraceFrame = { name: string; line: number };

export type TraceStep = {
	line: number;
	locals: TraceLocal[];
	stack: TraceFrame[];
	run: number;
	storage: number;
};

export type StoredValue = { key: string; value: string; changed: boolean };

type StorageState = { key: string; value: string }[];

type Recording = {
	steps?: TraceStep[];
	storage?: StorageState[];
	runs?: string[];
	full?: boolean;
	error?: string;
};

/** A recording of main.lua on the phone, line by line, that the studio steps through forwards and back. */
export class Debugger {
	private readonly breakpointsSignal = createSignal<number[]>([]);
	private readonly stepsSignal = createSignal<TraceStep[]>([]);
	private readonly storageSignal = createSignal<StorageState[]>([]);
	private readonly indexSignal = createSignal(0);
	private readonly recordedSignal = createSignal<string | undefined>(undefined);
	private readonly runsSignal = createSignal<string[]>([]);
	private readonly recordingSignal = createSignal(false);
	private readonly errorSignal = createSignal<string | undefined>(undefined);

	get breakpoints(): number[] {
		return this.breakpointsSignal[0]();
	}

	get steps(): TraceStep[] {
		return this.stepsSignal[0]();
	}

	get index(): number {
		return this.indexSignal[0]();
	}

	get error(): string | undefined {
		return this.errorSignal[0]();
	}

	get current(): TraceStep | undefined {
		return this.steps[this.index];
	}

	/** Whether the phone is recording now. */
	get recording(): boolean {
		return this.recordingSignal[0]();
	}

	/**
	 * Names the part of the plugin a step ran in.
	 * @param step The recorded step.
	 * @returns The name, such as `timer`.
	 */
	runningAt(step: TraceStep): string {
		return (this.runsSignal[0]()[step.run] || 'main.lua').replaceAll('_', ' ');
	}

	/**
	 * What astral.storage held when a step ran, marking keys its latest write changed.
	 * @param step The recorded step.
	 * @returns Each stored key with its value.
	 */
	storageAt(step: TraceStep): StoredValue[] {
		const states = this.storageSignal[0]();
		const state = states[step.storage - 1] ?? [];
		const before = new Map(
			(states[step.storage - 2] ?? []).map((entry) => [entry.key, entry.value]),
		);

		return state.map((entry) => ({ ...entry, changed: before.get(entry.key) !== entry.value }));
	}

	/**
	 * Whether the recording was made from other source than the editor holds now.
	 * @param source The editor's source.
	 * @returns True when lines may no longer match.
	 */
	stale(source: string): boolean {
		const recorded = this.recordedSignal[0]();

		return recorded !== undefined && recorded !== source;
	}

	/**
	 * Adds or removes a breakpoint.
	 * @param line The line.
	 */
	toggle(line: number) {
		const current = this.breakpoints;
		const next = current.includes(line)
			? current.filter((entry) => entry !== line)
			: [...current, line].toSorted((a, b) => a - b);

		this.breakpointsSignal[1](() => next);
		flush();
	}

	/**
	 * Loads the plugin again on the phone and keeps every line it runs until the recording stops.
	 * @param session The session whose plugin to record.
	 */
	async record(session: Session) {
		this.recordedSignal[1](session.source);
		this.errorSignal[1](undefined);

		try {
			const { error } = await session.control.debug<Recording>('record');

			if (error) {
				throw new Error(error);
			}

			this.recordingSignal[1](true);
			flush();
			await session.control.reload();
		} catch (error) {
			this.recordingSignal[1](false);
			this.errorSignal[1]((error as Error).message);
		}

		flush();
	}

	/**
	 * Ends the recording and pauses at its first breakpoint.
	 * @param session The session being recorded.
	 */
	async stop(session: Session) {
		const recorded = await session.control
			.debug<Recording>('stopRecording')
			.catch((error: Error): Recording => ({ error: error.message }));
		const steps = recorded.steps ?? [];

		this.recordingSignal[1](false);
		this.stepsSignal[1](() => steps);
		this.storageSignal[1](() => recorded.storage ?? []);
		this.runsSignal[1](() => recorded.runs ?? []);
		this.errorSignal[1](
			recorded.error ??
				(recorded.full
					? 'The recording is full; it keeps the first lines that ran.'
					: undefined),
		);
		this.indexSignal[1](() => {
			const first = steps.findIndex((step) => this.breakpoints.includes(step.line));

			return first === -1 ? 0 : first;
		});
		flush();
	}

	/**
	 * Moves to a step.
	 * @param index The step's index, clamped to the recording.
	 */
	go(index: number) {
		this.indexSignal[1](Math.min(Math.max(0, index), Math.max(0, this.steps.length - 1)));
		flush();
	}

	/** Moves one line forwards. */
	stepForward() {
		this.go(this.index + 1);
	}

	/** Moves one line back. */
	stepBack() {
		this.go(this.index - 1);
	}

	/** Moves to the next step in the same or an outer function. */
	stepOver() {
		const depth = this.current?.stack.length ?? 0;
		const next = this.steps.findIndex(
			(step, index) => index > this.index && step.stack.length <= depth,
		);

		this.go(next === -1 ? this.steps.length - 1 : next);
	}

	/** Moves to the next step that stops on a breakpoint, or the last step. */
	continue() {
		const next = this.steps.findIndex(
			(step, index) => index > this.index && this.breakpoints.includes(step.line),
		);

		this.go(next === -1 ? this.steps.length - 1 : next);
	}

	/** Moves to the previous step that stops on a breakpoint, or the first step. */
	reverseContinue() {
		const previous = this.steps.findLastIndex(
			(step, index) => index < this.index && this.breakpoints.includes(step.line),
		);

		this.go(previous === -1 ? 0 : previous);
	}
}
