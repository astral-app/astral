const MOST_PLAYERS = 8;

type Owned = { owner: string; id: number };

type Player = Owned & { audio: HTMLAudioElement };

type Spoken = Owned & { utterance: SpeechSynthesisUtterance };

/**
 * @description The sounds and spoken texts of the simulated phone, each with the addon it belongs to, as on a real one.
 */
export class PhoneSounds {
	#players: Player[] = [];
	#speaking?: Spoken;
	#waiting: Spoken[] = [];

	/**
	 * @description Plays a sound beside those that already play, and drops the oldest when there are too many.
	 * @param owner The addon, or the part of astral, that plays it.
	 * @param id The number of the sound.
	 * @param audio The sound.
	 * @returns When it plays, or an error when the browser does not allow it.
	 */
	async play(owner: string, id: number, audio: HTMLAudioElement) {
		this.#players = this.#players.filter((player) => !player.audio.ended);

		if (this.#players.length >= MOST_PLAYERS) {
			this.#players.shift()?.audio.pause();
		}

		this.#players.push({ owner, id, audio });

		await audio.play();
	}

	/**
	 * @description Reads a text aloud after those that wait already.
	 * @param owner The addon that asked for it.
	 * @param id The number of the text.
	 * @param text The text.
	 */
	speak(owner: string, id: number, text: string) {
		const spoken = { owner, id, utterance: new SpeechSynthesisUtterance(text) };
		const goOn = () => {
			if (this.#speaking === spoken) {
				this.#speaking = undefined;
				this.speakNext();
			}
		};

		spoken.utterance.addEventListener('end', goOn);
		spoken.utterance.addEventListener('error', goOn);
		this.#waiting.push(spoken);
		this.speakNext();
	}

	/**
	 * @description Ends one sound or text of an owner, or all of them. Those of others go on.
	 * @param owner Whose sounds end.
	 * @param id The number of the only one to end.
	 */
	stop(owner: string, id?: number) {
		const ends = (sound: Owned) =>
			sound.owner === owner && (id === undefined || sound.id === id);

		for (const { audio } of this.#players.filter(ends)) {
			audio.pause();
		}

		this.#players = this.#players.filter((player) => !ends(player));
		this.#waiting = this.#waiting.filter((spoken) => !ends(spoken));

		if (this.#speaking && ends(this.#speaking)) {
			this.#speaking = undefined;
			speechSynthesis.cancel();
			this.speakNext();
		}
	}

	private speakNext() {
		if (this.#speaking) {
			return;
		}

		this.#speaking = this.#waiting.shift();

		if (this.#speaking) {
			speechSynthesis.speak(this.#speaking.utterance);
		}
	}
}
