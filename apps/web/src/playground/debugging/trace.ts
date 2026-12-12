import { createSignal, flush } from 'solid-js';

import { engine } from '~/playground/engine/engine';
import type { Session } from '~/playground/session';

export type TraceLocal = { name: string; value: string };

export type TraceFrame = { name: string; line: number };

export type TraceStep = {
	line: number;
	locals: TraceLocal[];
	stack: TraceFrame[];
	step?: number;
	storage?: number;
};

export type StoredValue = { key: string; value: string; changed: boolean };

type StorageState = { key: string; value: string }[];

type TraceReply = {
	trace?: TraceStep[] | Record<string, never>;
	storage_states?: StorageState[] | Record<string, never>;
	error?: string;
};

function stepsOf(reply: TraceReply): TraceStep[] {
	return Array.isArray(reply.trace)
		? reply.trace.map((step) => ({
				...step,
				locals: Array.isArray(step.locals) ? step.locals : [],
				stack: Array.isArray(step.stack) ? step.stack : [],
			}))
		: [];
}

function storageOf(reply: TraceReply): StorageState[] {
	return Array.isArray(reply.storage_states)
		? reply.storage_states.map((state) => (Array.isArray(state) ? state : []))
		: [];
}

function parseReply(text: string): TraceReply {
	try {
		return JSON.parse(text) as TraceReply;
	} catch {
		return { error: text || 'The traced run returned nothing.' };
	}
}

/** A recorded run of main.lua, line by line, that the studio steps through forwards and back. */
export class Debugger {
	private readonly breakpointsSignal = createSignal<number[]>([]);
	private readonly stepsSignal = createSignal<TraceStep[]>([]);
	private readonly storageSignal = createSignal<StorageState[]>([]);
	private readonly indexSignal = createSignal(0);
	private readonly recordedSignal = createSignal<string | undefined>(undefined);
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

	/**
	 * What astral.storage held when a step ran, marking keys its latest write changed.
	 * @param step The recorded step.
	 * @returns Each stored key with its value.
	 */
	storageAt(step: TraceStep): StoredValue[] {
		const states = this.storageSignal[0]();
		const state = states[(step.storage ?? 0) - 1] ?? [];
		const before = new Map(
			(states[(step.storage ?? 0) - 2] ?? []).map((entry) => [entry.key, entry.value]),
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
	 * Runs the session's plugin once with a line hook and keeps every step it took, paused at the first breakpoint.
	 * @param session The session whose source and interactions to replay.
	 */
	record(session: Session) {
		const reply = parseReply(engine.trace(session.harness(), session.source));
		const steps = stepsOf(reply);

		this.stepsSignal[1](() => steps);
		this.storageSignal[1](() => storageOf(reply));
		this.recordedSignal[1](session.source);
		this.errorSignal[1](reply.error);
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
