import { Wire } from '~/studio/co-edit/wire';

const LARGEST_MESSAGE = 64 * 1024;

class Channel extends EventTarget {
	readyState = 'open';
	other?: Channel;

	send(data: Uint8Array<ArrayBuffer>) {
		if (data.length > LARGEST_MESSAGE) {
			throw new TypeError('The message is too large.');
		}

		const copy = data.slice().buffer;

		queueMicrotask(() =>
			this.other?.dispatchEvent(new MessageEvent('message', { data: copy })),
		);
	}

	close() {
		if (this.readyState === 'closed') {
			return;
		}

		this.readyState = 'closed';
		this.dispatchEvent(new Event('close'));
		this.other?.close();
	}
}

/**
 * Two studios' ends of one data channel.
 * @param again Finds each studio's next wire after this one is lost.
 * @returns The first studio's wire and the second's.
 */
export function linkedWires(again?: () => Promise<[Wire, Wire]>): [Wire, Wire] {
	const [left, right] = [new Channel(), new Channel()];

	left.other = right;
	right.other = left;

	return [
		new Wire(left as unknown as RTCDataChannel, again && (async () => (await again())[0])),
		new Wire(right as unknown as RTCDataChannel, again && (async () => (await again())[1])),
	];
}

/**
 * Waits until everything sent has arrived.
 * @returns Once it has.
 */
export function settled(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 20));
}
