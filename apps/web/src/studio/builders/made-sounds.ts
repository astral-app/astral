import { DISCORD_SOUNDS } from '~/addons/discord-sounds';
import { soundWav, type Sound } from '~/studio/engine/tools';
import { fromBase64 } from '~/studio/workspace/pack-store';

import { soundFile, type SoundFile, type SoundName, type SoundPack } from './sound-pack';

const MADE_HERE = 'astral\0\0';

/** The end of a sound file that says astral made it, as `crates/sounds` writes it. */
export const MADE_HERE_CHUNK = new TextEncoder().encode(
	`LIST\x14\0\0\0INFOISFT\x08\0\0\0${MADE_HERE}`,
);

/**
 * Whether the sound maker made a file, so making the pack again may replace it.
 * @param file The file.
 * @returns False for a sound someone uploaded.
 */
export function wasMade(file: Pick<SoundFile, 'bytes'>): boolean {
	const end = file.bytes.subarray(-MADE_HERE.length);

	return new TextDecoder('latin1').decode(end) === MADE_HERE;
}

/**
 * Makes one of a pack's sounds.
 * @param sound The sound to vary.
 * @param event Which of Discord's sounds it is for.
 * @returns The wav file.
 */
export function makeSound(sound: Sound, event: SoundName): SoundFile {
	return soundFile('wav', fromBase64(soundWav(sound, event)));
}

/**
 * Which sounds making a whole pack replaces: all but the uploaded ones.
 * @param pack The pack.
 * @returns Their names.
 */
export function soundsToMake(pack: SoundPack): SoundName[] {
	return DISCORD_SOUNDS.map(({ sound }) => sound).filter((sound) => {
		const file = pack.sounds[sound];

		return !file || wasMade(file);
	});
}

/**
 * Fills a pack with variations of one sound and leaves uploaded files alone.
 * @param pack The pack, or a draft of it.
 * @param sound The sound to vary.
 */
export function fillPack(pack: SoundPack, sound: Sound): void {
	for (const event of soundsToMake(pack)) {
		const old = pack.sounds[event];

		if (old) {
			URL.revokeObjectURL(old.url);
		}

		pack.sounds[event] = makeSound(sound, event);
	}
}
