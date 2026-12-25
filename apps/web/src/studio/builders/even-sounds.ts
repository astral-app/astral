import { DISCORD_SOUNDS } from '~/addons/discord-sounds';

import { MADE_HERE_CHUNK, wasMade } from './made-sounds';
import { samplesIn } from './sound-audio';
import { soundFile, type SoundFile, type SoundName, type SoundPack } from './sound-pack';
import { atLoudness, loudnessOf, sharedLoudness, wavFile } from './sound-samples';

const HEARD_DIFFERENCE = 0.1;

type Heard = { sound: SoundName; file: SoundFile; samples: Float32Array<ArrayBuffer> };

/** What evening out a pack changed. */
export type EvenSounds = {
	sounds: Partial<Record<SoundName, SoundFile>>;
	/** The sounds this browser couldn't read. */
	unread: SoundName[];
};

/**
 * Brings a pack's sounds to the same loudness, that of the middle one.
 * @param pack The pack.
 * @param read Reads a sound file's samples.
 * @returns New files for the sounds that were clearly louder or quieter.
 */
export async function evenSounds(
	pack: Pick<SoundPack, 'sounds'>,
	read = samplesIn,
): Promise<EvenSounds> {
	const heard: Heard[] = [];
	const even: EvenSounds = { sounds: {}, unread: [] };

	for (const { sound } of DISCORD_SOUNDS) {
		const file = pack.sounds[sound];

		if (!file) {
			continue;
		}

		try {
			heard.push({ sound, file, samples: await read(file.bytes) });
		} catch {
			even.unread.push(sound);
		}
	}

	const loudness = sharedLoudness(heard.map(({ samples }) => loudnessOf(samples)));

	for (const { sound, file, samples } of heard) {
		const levelled = atLoudness(samples, loudness);
		const change = Math.abs(loudnessOf(levelled) / loudnessOf(samples) - 1);

		if (change > HEARD_DIFFERENCE) {
			even.sounds[sound] = soundFile(
				'wav',
				wavFile(levelled, wasMade(file) ? MADE_HERE_CHUNK : undefined),
			);
		}
	}

	return even;
}
