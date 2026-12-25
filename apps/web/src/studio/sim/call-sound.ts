const SOUNDS = '/discord-assets/sounds';
const RINGTONE = `${SOUNDS}/call_ringing.mp3`;
const LOWEST_PITCH = 95;
const PITCH_RANGE = 135;
const LOUDNESS = 0.16;
const FADE = 0.06;
const WIDTH = 1.4;
const HEIGHT = 0.6;
const DISTANCE = 1;
const VOWELS = [520, 1180, 2450];
const NARROWNESS = 7;
const SYLLABLES_PER_SECOND = 4.3;
const PHRASES_PER_SECOND = 0.7;

/** Someone who speaks, and where their tile is: from -1 to 1, left to right and bottom to top. */
export type Speaker = { id: string; place: [number, number] };

/** What a call sounds like right now. */
export type CallState = { ringing: boolean; speakers: Speaker[] };

type Murmur = { panner: PannerNode; loudness: GainNode; sources: OscillatorNode[] };

/**
 * How someone's murmur sounds: always the same for the same person.
 * @param id The person.
 * @returns The pitch in hertz and the vowel's frequencies.
 */
export function voiceOf(id: string): { pitch: number; vowels: number[] } {
	let mixed = 0;

	for (const letter of id) {
		mixed = (mixed * 31 + letter.charCodeAt(0)) % 9973;
	}

	const share = mixed / 9973;

	return {
		pitch: LOWEST_PITCH + share * PITCH_RANGE,
		vowels: VOWELS.map((vowel) => vowel * (0.9 + share * 0.3)),
	};
}

/**
 * Where a tile's sound comes from, in front of the listener.
 * @param place Where the tile is.
 * @returns The position in Web Audio's space.
 */
export function positionOf([across, up]: Speaker['place']): [number, number, number] {
	return [across * WIDTH, up * HEIGHT, -DISTANCE];
}

/** Rings, and murmurs for whoever speaks in a call from where their tile is. */
export class CallSound {
	private audio: AudioContext | undefined;
	private ringtone: HTMLAudioElement | undefined;
	private readonly murmurs = new Map<string, Murmur>();

	/**
	 * Changes what is heard to what happens in the call.
	 * @param state Whether it rings and who speaks.
	 */
	hear({ ringing, speakers }: CallState) {
		this.ring(ringing);

		for (const id of this.murmurs.keys()) {
			if (!speakers.some((speaker) => speaker.id === id)) {
				this.hush(id);
			}
		}

		for (const speaker of speakers) {
			this.murmur(speaker);
		}
	}

	/**
	 * Plays one of Discord's own call sounds once.
	 * @param name The sound's name.
	 */
	play(name: string) {
		void new Audio(`${SOUNDS}/${name}.mp3`).play().catch(() => undefined);
	}

	/** Goes silent for good. */
	close() {
		this.hear({ ringing: false, speakers: [] });
		void this.audio?.close();
		this.audio = undefined;
	}

	private ring(on: boolean) {
		if (!on) {
			this.ringtone?.pause();
			this.ringtone = undefined;

			return;
		}

		if (!this.ringtone) {
			this.ringtone = new Audio(RINGTONE);
			this.ringtone.loop = true;
			void this.ringtone.play().catch(() => undefined);
		}
	}

	private place(panner: PannerNode, place: Speaker['place']) {
		const [x, y, z] = positionOf(place);

		panner.positionX.value = x;
		panner.positionY.value = y;
		panner.positionZ.value = z;
	}

	private murmur({ id, place }: Speaker) {
		const known = this.murmurs.get(id);

		if (known) {
			this.place(known.panner, place);

			return;
		}

		const audio = (this.audio ??= new AudioContext());
		const { pitch, vowels } = voiceOf(id);
		const panner = new PannerNode(audio, { panningModel: 'HRTF' });
		const loudness = new GainNode(audio, { gain: 0 });
		const syllables = new GainNode(audio, { gain: 0.5 });
		const voice = new OscillatorNode(audio, { type: 'sawtooth', frequency: pitch });
		const beat = new OscillatorNode(audio, { frequency: SYLLABLES_PER_SECOND });
		const phrase = new OscillatorNode(audio, { frequency: PHRASES_PER_SECOND });

		void audio.resume().catch(() => undefined);
		this.place(panner, place);

		for (const frequency of vowels) {
			voice
				.connect(
					new BiquadFilterNode(audio, { type: 'bandpass', frequency, Q: NARROWNESS }),
				)
				.connect(syllables);
		}

		beat.connect(new GainNode(audio, { gain: 0.5 })).connect(syllables.gain);
		phrase.connect(new GainNode(audio, { gain: pitch * 0.12 })).connect(voice.frequency);
		syllables.connect(loudness).connect(panner).connect(audio.destination);
		loudness.gain.setTargetAtTime(LOUDNESS, audio.currentTime, FADE);

		const sources = [voice, beat, phrase];

		sources.forEach((source) => source.start());
		this.murmurs.set(id, { panner, loudness, sources });
	}

	private hush(id: string) {
		const murmur = this.murmurs.get(id);

		if (!murmur || !this.audio) {
			return;
		}

		const now = this.audio.currentTime;

		this.murmurs.delete(id);
		murmur.loudness.gain.setTargetAtTime(0, now, FADE);
		murmur.sources.forEach((source) => source.stop(now + FADE * 6));
	}
}
