import { mayLoad } from './phone-media';
import { sampleFile } from './sample-files';

const OGG = 'audio/ogg; codecs=opus';

/** Where in a voice message to play from, and how fast. */
export type VoicePlace = { at: number; speed: number };

let playing: HTMLAudioElement | undefined;

/**
 * Where a voice message is played from. Older Safaris cannot play Ogg, so the studio's own sample is also there as M4A.
 * @param url The recording's address on Discord.
 * @param playsOgg Whether the browser plays Ogg with Opus.
 * @returns The address to play.
 */
export function voiceSource(url: string, playsOgg: boolean): string {
	const sample = sampleFile(url);

	return sample && !playsOgg ? sample.replace(/\.ogg$/, '.m4a') : (sample ?? url);
}

/** Stops the voice message that plays. */
export function stopVoice() {
	playing?.pause();
	playing = undefined;
}

/**
 * Plays a voice message in place of the one before.
 * @param url The recording's address on Discord.
 * @param place Where to start, and how fast to play.
 * @returns Resolves once it plays. Rejects when the browser cannot play it.
 */
export async function playVoice(url: string, { at, speed }: VoicePlace) {
	stopVoice();

	const audio = new Audio();
	const source = voiceSource(url, audio.canPlayType(OGG) !== '');

	if (!mayLoad(source)) {
		return;
	}

	audio.src = source;
	audio.currentTime = at;
	audio.playbackRate = speed;
	playing = audio;
	await audio.play();
}
