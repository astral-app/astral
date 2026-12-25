import { closeStream, openStream, recordStream } from '~/studio/sim/captures';
import { fromBase64 } from '~/studio/workspace/pack-store';

import { SAMPLE_RATE } from './sound-samples';

const PLAIN_MICROPHONE: MediaStreamConstraints = {
	audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
};
const NO_MICROPHONE = {
	denied: 'Allow the microphone for this page in the browser, then try again.',
	unavailable: "This browser can't reach a microphone.",
};

export type Recording = { stop: () => Promise<Float32Array<ArrayBuffer>> };

/**
 * Reads a sound file the browser can play.
 * @param bytes The file's contents.
 * @returns Its samples in one channel, at the rate a pack's sounds have.
 */
export async function samplesIn(bytes: Uint8Array): Promise<Float32Array<ArrayBuffer>> {
	const audio = new OfflineAudioContext(1, 1, SAMPLE_RATE);
	const sound = await audio.decodeAudioData(Uint8Array.from(bytes).buffer);
	const mixed = new Float32Array(sound.length);

	for (let channel = 0; channel < sound.numberOfChannels; channel += 1) {
		for (const [place, sample] of sound.getChannelData(channel).entries()) {
			mixed[place] += sample / sound.numberOfChannels;
		}
	}

	return mixed;
}

/**
 * Records the microphone as it sounds, without the changes browsers make for calls.
 * @returns The running recording; stopping it turns the microphone off.
 */
export async function recordMicrophone(): Promise<Recording> {
	const stream = await openStream(PLAIN_MICROPHONE);

	if (typeof stream === 'string') {
		throw new Error(NO_MICROPHONE[stream]);
	}

	const recorder = recordStream(stream);

	return {
		stop: async () => {
			try {
				const { data } = await recorder.stop();

				return await samplesIn(fromBase64(String(data)));
			} finally {
				closeStream(stream);
			}
		},
	};
}
