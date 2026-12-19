import type { PhoneFrame } from './phone-worker';

const SEQUENCE = 0;
const LENGTH = 1;
const TAKEN = 2;
const HEADER_INTS = 3;
const HEADER_BYTES = 16;
const CAPACITY_BYTES = 8 * 1024 * 1024;

export type FrameMailbox = SharedArrayBuffer;

/**
 * Opens shared memory the phone's worker writes frames into, when the page is cross-origin isolated.
 * @returns The mailbox, or undefined where the browser does not share memory.
 */
export function openMailbox(): FrameMailbox | undefined {
	if (!globalThis.crossOriginIsolated || typeof SharedArrayBuffer === 'undefined') {
		return undefined;
	}

	return new SharedArrayBuffer(HEADER_BYTES + CAPACITY_BYTES);
}

/**
 * Writes frames for the painter, replacing any it has not read yet.
 * @param mailbox The shared memory.
 * @param frames The frames, oldest first.
 * @returns Whether they fit; frames that do not go by message instead.
 */
export function postFrames(mailbox: FrameMailbox, frames: PhoneFrame[]): boolean {
	const bytes = new TextEncoder().encode(JSON.stringify(frames));

	if (bytes.length > mailbox.byteLength - HEADER_BYTES) {
		return false;
	}

	const header = new Int32Array(mailbox, 0, HEADER_INTS);

	Atomics.add(header, SEQUENCE, 1);
	new Uint8Array(mailbox, HEADER_BYTES, bytes.length).set(bytes);
	Atomics.store(header, LENGTH, bytes.length);
	Atomics.add(header, SEQUENCE, 1);
	Atomics.notify(header, SEQUENCE);

	return true;
}

/**
 * Reads the frames written since the painter last looked.
 * @param mailbox The shared memory.
 * @param seen The sequence number of the last read.
 * @returns The new sequence and frames, or undefined when nothing new is complete.
 */
export function takeFrames(
	mailbox: FrameMailbox,
	seen: number,
): { sequence: number; frames: PhoneFrame[] } | undefined {
	const header = new Int32Array(mailbox, 0, HEADER_INTS);
	const sequence = Atomics.load(header, SEQUENCE);

	if (sequence === seen || sequence % 2 === 1) {
		return undefined;
	}

	const length = Atomics.load(header, LENGTH);
	const copy = new Uint8Array(mailbox, HEADER_BYTES, length).slice();

	if (Atomics.load(header, SEQUENCE) !== sequence) {
		return undefined;
	}

	Atomics.store(header, TAKEN, sequence);

	return { sequence, frames: JSON.parse(new TextDecoder().decode(copy)) as PhoneFrame[] };
}

/**
 * Whether the painter has read everything written so far.
 * @param mailbox The shared memory.
 * @returns Whether the last write was taken.
 */
export function wasTaken(mailbox: FrameMailbox): boolean {
	const header = new Int32Array(mailbox, 0, HEADER_INTS);

	return Atomics.load(header, TAKEN) === Atomics.load(header, SEQUENCE);
}
