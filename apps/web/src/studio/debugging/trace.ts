import { createSignal, flush } from 'solid-js';

import type { Session } from '~/studio/session';

export type TraceLocal = { name: string; value: string };

export type TraceFrame = { name: string; line: number };

export type TraceStep = {
	line: number;
	locals: TraceLocal[];
	stack: TraceFrame[];
	run: number;
	storage: number;
};

type Stored = { from: 'storage' | 'settings'; key: string; value: string };

/** A value in `astral.storage` or a setting, and whether the step's line changed it. */
export type StoredValue = Stored & { changed: boolean };

type StorageState = Stored[];

/** A part of the plugin that ran, and how often it started. */
export type Started = { name: string; times: number };

type CompactStep = [line: number, run: number, storage: number, frames: number, locals: number];

type Pair = [number, number];

type Recording = {
	steps?: CompactStep[];
	texts?: string[];
	frames?: Pair[][];
	locals?: Pair[][];
	storage?: StorageState[];
	runs?: string[];
	/** For each run whether it started there, rather than went on after another. */
	starts?: boolean[];
	full?: boolean;
	error?: string;
};

type Compact = { steps: CompactStep[]; texts: string[]; frames: Pair[][]; locals: Pair[][] };

function storedName({ from, key }: Stored): string {
	return `${from}.${key}`;
}

const EMPTY: Compact = { steps: [], texts: [], frames: [], locals: [] };

const LINE = 0;
const RUN = 1;
const STORAGE = 2;
const FRAMES = 3;
const LOCALS = 4;

function toggled(names: string[], name: string): string[] {
	return names.includes(name) ? names.filter((entry) => entry !== name) : [...names, name];
}

/** A recording of main.lua on the phone, line by line, that the studio steps through forwards and back. */
export class Debugger {
	private readonly breakpointsSignal = createSignal<number[]>([]);
	private readonly compactSignal = createSignal<Compact>(EMPTY);
	private readonly storageSignal = createSignal<StorageState[]>([]);
	private readonly indexSignal = createSignal(0);
	private readonly recordedSignal = createSignal<string | undefined>(undefined);
	private readonly runsSignal = createSignal<string[]>([]);
	private readonly startsSignal = createSignal<boolean[]>([]);
	private readonly stopNamesSignal = createSignal<string[]>([]);
	private readonly stopKeysSignal = createSignal<string[]>([]);
	private readonly recordingSignal = createSignal(false);
	private readonly errorSignal = createSignal<string | undefined>(undefined);

	get breakpoints(): number[] {
		return this.breakpointsSignal[0]();
	}

	/** How many lines the recording holds. */
	get count(): number {
		return this.compactSignal[0]().steps.length;
	}

	get index(): number {
		return this.indexSignal[0]();
	}

	get error(): string | undefined {
		return this.errorSignal[0]();
	}

	get current(): TraceStep | undefined {
		return this.stepAt(this.index);
	}

	/**
	 * Expands one recorded line into its locals and call stack.
	 * @param index The step's index.
	 * @returns The step, or undefined outside the recording.
	 */
	stepAt(index: number): TraceStep | undefined {
		const { steps, texts, frames, locals } = this.compactSignal[0]();
		const step = steps[index];

		if (!step) {
			return undefined;
		}

		return {
			line: step[LINE],
			run: step[RUN],
			storage: step[STORAGE],
			locals: (locals[step[LOCALS]] ?? []).map(([name, value]) => ({
				name: texts[name] ?? '',
				value: texts[value] ?? '',
			})),
			stack: (frames[step[FRAMES]] ?? []).map(([name, line]) => ({
				name: texts[name] ?? '',
				line,
			})),
		};
	}

	private lineAt(index: number): number | undefined {
		return this.compactSignal[0]().steps[index]?.[LINE];
	}

	private depthAt(index: number): number {
		const { steps, frames } = this.compactSignal[0]();
		const step = steps[index];

		return step ? (frames[step[FRAMES]]?.length ?? 0) : 0;
	}

	private find(from: number, direction: 1 | -1, matches: (index: number) => boolean): number {
		for (let index = from; index >= 0 && index < this.count; index += direction) {
			if (matches(index)) {
				return index;
			}
		}

		return -1;
	}

	private stopsAt(index: number): boolean {
		const line = this.lineAt(index);

		return (
			line !== undefined &&
			(this.breakpoints.includes(line) || this.entersChosen(index) || this.writes(index))
		);
	}

	private startAt(index: number): string | undefined {
		const { steps } = this.compactSignal[0]();
		const run = steps[index]?.[RUN];

		if (run === undefined || run === steps[index - 1]?.[RUN] || !this.startsSignal[0]()[run]) {
			return undefined;
		}

		return this.runsSignal[0]()[run] || undefined;
	}

	private entersChosen(index: number): boolean {
		const name = this.startAt(index);

		return name !== undefined && this.stopNamesSignal[0]().includes(name);
	}

	private writes(index: number): boolean {
		const names = this.stopKeysSignal[0]();

		if (names.length === 0) {
			return false;
		}

		const { steps } = this.compactSignal[0]();
		const states = this.storageSignal[0]();
		const before = steps[index]?.[STORAGE] ?? 0;
		const after = steps[index + 1]?.[STORAGE] ?? states.length;

		if (before === after) {
			return false;
		}

		const valueIn = (state: number, name: string) =>
			states[state - 1]?.find((entry) => storedName(entry) === name)?.value;

		return names.some((name) => valueIn(before, name) !== valueIn(after, name));
	}

	/** The parts of the plugin the recording can stop at, with how often each started. */
	get started(): Started[] {
		const times = new Map<string, number>();

		for (let index = 0; index < this.count; index += 1) {
			const name = this.startAt(index);

			if (name) {
				times.set(name, (times.get(name) ?? 0) + 1);
			}
		}

		return [...times].map(([name, count]) => ({ name, times: count }));
	}

	/**
	 * Whether the recording stops where a part of the plugin starts.
	 * @param name The part, such as `timer`.
	 * @returns True when it was chosen.
	 */
	stopsAtStart(name: string): boolean {
		return this.stopNamesSignal[0]().includes(name);
	}

	/**
	 * Stops where a part of the plugin starts, or no longer.
	 * @param name The part.
	 */
	toggleStart(name: string) {
		this.stopNamesSignal[1]((names) => toggled(names, name));
		flush();
	}

	/**
	 * Whether the recording stops at lines that change a stored value.
	 * @param entry The stored value or setting.
	 * @returns True when it was chosen.
	 */
	stopsAtChange(entry: Stored): boolean {
		return this.stopKeysSignal[0]().includes(storedName(entry));
	}

	/**
	 * Stops at lines that change a stored value, or no longer.
	 * @param entry The stored value or setting.
	 */
	toggleChange(entry: Stored) {
		this.stopKeysSignal[1]((names) => toggled(names, storedName(entry)));
		flush();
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
			(states[step.storage - 2] ?? []).map((entry) => [storedName(entry), entry.value]),
		);

		return state.map((entry) => ({
			...entry,
			changed: before.get(storedName(entry)) !== entry.value,
		}));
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
		const compact: Compact = {
			steps: recorded.steps ?? [],
			texts: recorded.texts ?? [],
			frames: recorded.frames ?? [],
			locals: recorded.locals ?? [],
		};

		this.recordingSignal[1](false);
		this.compactSignal[1](() => compact);
		this.storageSignal[1](() => recorded.storage ?? []);
		this.runsSignal[1](() => recorded.runs ?? []);
		this.startsSignal[1](() => recorded.starts ?? []);
		this.errorSignal[1](
			recorded.error ??
				(recorded.full
					? 'The recording is full; it keeps the first lines that ran.'
					: undefined),
		);
		this.indexSignal[1](() =>
			Math.max(
				0,
				this.find(0, 1, (index) => this.stopsAt(index)),
			),
		);
		flush();
	}

	/**
	 * Moves to a step.
	 * @param index The step's index, clamped to the recording.
	 */
	go(index: number) {
		this.indexSignal[1](Math.min(Math.max(0, index), Math.max(0, this.count - 1)));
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
		const depth = this.depthAt(this.index);
		const next = this.find(this.index + 1, 1, (index) => this.depthAt(index) <= depth);

		this.go(next === -1 ? this.count - 1 : next);
	}

	/** Moves to the previous step in the same or an outer function. */
	stepOverBack() {
		const depth = this.depthAt(this.index);
		const previous = this.find(this.index - 1, -1, (index) => this.depthAt(index) <= depth);

		this.go(previous === -1 ? 0 : previous);
	}

	/** Moves to the next step that stops, or the last step. */
	continue() {
		const next = this.find(this.index + 1, 1, (index) => this.stopsAt(index));

		this.go(next === -1 ? this.count - 1 : next);
	}

	/** Moves to the previous step that stops, or the first step. */
	reverseContinue() {
		const previous = this.find(this.index - 1, -1, (index) => this.stopsAt(index));

		this.go(previous === -1 ? 0 : previous);
	}

	/**
	 * Moves back to the line that gave a local the value it holds now.
	 * @param name The local's name.
	 */
	lastChange(name: string) {
		const value = this.localAt(this.index, name);
		const differs = this.find(this.index - 1, -1, (index) => {
			const earlier = this.localAt(index, name);

			return earlier !== undefined && earlier !== value;
		});

		const changed = this.find(differs + 1, 1, (index) => this.localAt(index, name) === value);
		const depth = this.depthAt(changed);
		const setter = this.find(changed - 1, -1, (index) => this.depthAt(index) <= depth);

		this.go(setter === -1 ? changed : setter);
	}

	private localAt(index: number, name: string): string | undefined {
		return this.stepAt(index)?.locals.find((local) => local.name === name)?.value;
	}
}
