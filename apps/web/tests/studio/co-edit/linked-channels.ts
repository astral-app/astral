import { Wire } from '~/studio/co-edit/wire';

class Channel extends EventTarget {
	readyState = 'open';
	other?: Channel;

	send(data: Uint8Array<ArrayBuffer>) {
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
 * @returns The first studio's wire and the second's.
 */
export function linkedWires(): [Wire, Wire] {
	const [left, right] = [new Channel(), new Channel()];

	left.other = right;
	right.other = left;

	return [
		new Wire(left as unknown as RTCDataChannel),
		new Wire(right as unknown as RTCDataChannel),
	];
}

/**
 * Waits until everything sent has arrived.
 * @returns Once it has.
 */
export function settled(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 20));
}
