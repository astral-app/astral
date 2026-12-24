import { Band } from './band';
import { BEATS_PER_BAR, writeBar } from './score';
import type { Track } from './sound-mode';

const BEATS_PER_MINUTE = 72;
const BEAT = 60 / BEATS_PER_MINUTE;
const BAR = BEAT * BEATS_PER_BAR;
const AHEAD = 4;
const CHECK_EVERY = 1000;
const LEAD_IN = 0.15;
const REST_AFTER = 1500;
const LOCK = 'astral.studio.sound';
const GESTURES = ['pointerdown', 'keydown'] as const;

/** How loud each track should be, from 0 to 1. */
export type Volumes = Record<Track, number>;

/** Plays the studio's music after the first click or key press, in one tab at a time. */
export class Player {
	private audio: AudioContext | undefined;
	private band: Band | undefined;
	private timer: ReturnType<typeof setInterval> | undefined;
	private rest: ReturnType<typeof setTimeout> | undefined;
	private bar = 0;
	private next = 0;
	private volumes: Volumes = { music: 0, chimes: 0 };
	private readonly closed = new AbortController();

	constructor() {
		for (const gesture of GESTURES) {
			window.addEventListener(gesture, () => this.wake(), {
				signal: this.closed.signal,
				capture: true,
			});
		}
	}

	/**
	 * Changes the volumes; both at 0 stops the sound entirely.
	 * @param volumes The new volumes.
	 */
	setVolumes(volumes: Volumes) {
		this.volumes = volumes;
		this.apply();
	}

	/** Stops for good. */
	close() {
		this.closed.abort();
		clearInterval(this.timer);
		clearTimeout(this.rest);
		void this.audio?.close();
	}

	private get audible(): boolean {
		return this.volumes.music > 0 || this.volumes.chimes > 0;
	}

	private wake() {
		if (!this.audible || this.audio) {
			return;
		}

		const audio = new AudioContext({ latencyHint: 'playback' });

		this.audio = audio;
		void navigator.locks
			.request(LOCK, { signal: this.closed.signal }, () => {
				this.begin(audio);

				return new Promise<void>((done) => {
					this.closed.signal.addEventListener('abort', () => done(), { once: true });
				});
			})
			.catch(() => undefined);
	}

	private begin(audio: AudioContext) {
		this.band = new Band(audio);
		this.next = audio.currentTime + LEAD_IN;
		this.timer = setInterval(() => this.write(), CHECK_EVERY);
		this.apply();
		this.write();
	}

	private apply() {
		const { audio, band } = this;

		clearTimeout(this.rest);

		if (!audio || !band) {
			return;
		}

		band.setVolume('music', this.volumes.music);
		band.setVolume('chimes', this.volumes.chimes);

		if (this.audible) {
			void audio.resume();
		} else {
			this.rest = setTimeout(() => void audio.suspend(), REST_AFTER);
		}
	}

	private write() {
		const { audio, band } = this;

		if (!audio || !band || audio.state !== 'running') {
			return;
		}

		this.next = Math.max(this.next, audio.currentTime + LEAD_IN);

		while (this.next < audio.currentTime + AHEAD) {
			for (const note of writeBar(this.bar, Math.random)) {
				band.play(note, this.next + note.beat * BEAT, BEAT);
			}

			this.bar += 1;
			this.next += BAR;
		}
	}
}
