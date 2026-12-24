import type { Track } from './sound-mode';
import type { Instrument, Note } from './score';

type Hit = { at: number; length: number; pitch: number; force: number };

const A4 = 440;
const A4_PITCH = 69;
const NOISE_SECONDS = 2;
const CRACKLE_SECONDS = 7;
const CRACKLES = 60;
const REVERB_SECONDS = 3.2;
const FADE = 0.25;
const SILENCE = 0.0001;
const CHIME_PARTIALS = [
	{ ratio: 1, force: 1, ring: 1 },
	{ ratio: 2.76, force: 0.45, ring: 0.6 },
	{ ratio: 5.4, force: 0.2, ring: 0.35 },
	{ ratio: 8.93, force: 0.08, ring: 0.2 },
] as const;

function frequency(pitch: number): number {
	return A4 * 2 ** ((pitch - A4_PITCH) / 12);
}

/** The instruments, played with the browser's own oscillators and noise, so there is no recording to download. */
export class Band {
	private readonly tracks: Record<Track, GainNode>;
	private readonly keys: BiquadFilterNode;
	private readonly drums: GainNode;
	private readonly chimes: GainNode;
	private readonly wow: GainNode;
	private readonly noise: AudioBuffer;

	constructor(private readonly audio: AudioContext) {
		const limiter = new DynamicsCompressorNode(audio, { threshold: -14, ratio: 4 });
		const warmth = new BiquadFilterNode(audio, { type: 'lowpass', frequency: 3400 });

		limiter.connect(audio.destination);
		this.tracks = {
			music: new GainNode(audio, { gain: 0 }),
			chimes: new GainNode(audio, { gain: 0 }),
		};
		this.tracks.music.connect(limiter);
		this.tracks.chimes.connect(limiter);
		warmth.connect(this.tracks.music);
		this.noise = this.fill(NOISE_SECONDS, () => Math.random() * 2 - 1);

		this.keys = new BiquadFilterNode(audio, { type: 'lowpass', frequency: 1500 });
		this.keys.connect(warmth);
		this.drums = new GainNode(audio, { gain: 0.55 });
		this.drums.connect(warmth);

		this.wow = new GainNode(audio, { gain: 5 });
		const drift = new OscillatorNode(audio, { frequency: 0.35 });
		drift.connect(this.wow);
		drift.start();

		this.chimes = new GainNode(audio, { gain: 0.22 });
		this.chimes.connect(this.tracks.chimes);
		const room = new ConvolverNode(audio, { buffer: this.room() });
		this.chimes.connect(room).connect(this.tracks.chimes);
		this.crackle(warmth);
	}

	/**
	 * Fades a track to a volume.
	 * @param track The track.
	 * @param volume The volume, from 0 to 1.
	 */
	setVolume(track: Track, volume: number) {
		this.tracks[track].gain.setTargetAtTime(volume ** 2, this.audio.currentTime, FADE);
	}

	/**
	 * Plays a note.
	 * @param note The note.
	 * @param at When, on the audio clock.
	 * @param beatSeconds A beat's length in seconds.
	 */
	play(note: Note, at: number, beatSeconds: number) {
		this.instruments[note.instrument]({
			at,
			length: note.length * beatSeconds,
			pitch: note.pitch,
			force: note.force,
		});
	}

	private readonly instruments: Record<Instrument, (hit: Hit) => void> = {
		keys: (hit) => {
			const level = this.envelope({ ...hit, force: hit.force * 0.16 }, 0.012, this.keys);

			this.tone('triangle', frequency(hit.pitch), hit, level, true);
			this.tone('sine', frequency(hit.pitch + 12), hit, level, true);
		},
		lead: (hit) => {
			const level = this.envelope({ ...hit, force: hit.force * 0.22 }, 0.03, this.keys);

			this.tone('sine', frequency(hit.pitch), hit, level, true);
		},
		bass: (hit) => {
			const level = this.envelope({ ...hit, force: hit.force * 0.42 }, 0.02, this.keys);

			this.tone('sine', frequency(hit.pitch), hit, level);
		},
		kick: (hit) => {
			const length = 0.22;
			const level = this.envelope({ ...hit, length }, 0.003, this.drums);
			const drum = this.tone('sine', 110, { ...hit, length }, level);

			drum.frequency.setValueAtTime(110, hit.at);
			drum.frequency.exponentialRampToValueAtTime(42, hit.at + 0.12);
		},
		snare: (hit) =>
			this.burst({ ...hit, length: 0.17, force: hit.force * 0.5 }, 'bandpass', 1700),
		hat: (hit) =>
			this.burst({ ...hit, length: 0.05, force: hit.force * 0.35 }, 'highpass', 6500),
		chime: (hit) => {
			for (const { ratio, force, ring } of CHIME_PARTIALS) {
				const partial = { ...hit, force: hit.force * force, length: hit.length * ring };
				const level = this.envelope(partial, 0.004, this.chimes);

				this.tone('sine', frequency(hit.pitch) * ratio, partial, level);
			}
		},
	};

	private envelope(hit: Hit, attack: number, output: AudioNode): GainNode {
		const level = new GainNode(this.audio, { gain: 0 });

		level.gain.setValueAtTime(SILENCE, hit.at);
		level.gain.exponentialRampToValueAtTime(Math.max(SILENCE, hit.force), hit.at + attack);
		level.gain.exponentialRampToValueAtTime(SILENCE, hit.at + attack + hit.length);
		level.connect(output);

		return level;
	}

	private tone(
		type: OscillatorType,
		pitch: number,
		hit: Hit,
		output: AudioNode,
		drifts = false,
	): OscillatorNode {
		const tone = new OscillatorNode(this.audio, { type, frequency: pitch });

		if (drifts) {
			this.wow.connect(tone.detune);
			tone.addEventListener('ended', () => this.wow.disconnect(tone.detune), { once: true });
		}

		tone.addEventListener('ended', () => output.disconnect(), { once: true });
		tone.connect(output);
		tone.start(hit.at);
		tone.stop(hit.at + hit.length + 0.1);

		return tone;
	}

	private burst(hit: Hit, type: BiquadFilterType, pitch: number) {
		const source = new AudioBufferSourceNode(this.audio, { buffer: this.noise });
		const filter = new BiquadFilterNode(this.audio, { type, frequency: pitch, Q: 0.7 });
		const level = this.envelope(hit, 0.002, this.drums);

		source.addEventListener('ended', () => level.disconnect(), { once: true });
		source.connect(filter).connect(level);
		source.start(hit.at, Math.random() * (NOISE_SECONDS - hit.length));
		source.stop(hit.at + hit.length + 0.05);
	}

	private fill(seconds: number, sample: (index: number, length: number) => number): AudioBuffer {
		const length = Math.round(seconds * this.audio.sampleRate);
		const buffer = new AudioBuffer({ length, sampleRate: this.audio.sampleRate });

		buffer.getChannelData(0).forEach((_, index, data) => {
			data[index] = sample(index, length);
		});

		return buffer;
	}

	private room(): AudioBuffer {
		return this.fill(
			REVERB_SECONDS,
			(index, length) => (Math.random() * 2 - 1) * (1 - index / length) ** 3,
		);
	}

	private crackle(output: AudioNode) {
		const buffer = this.fill(CRACKLE_SECONDS, () => (Math.random() * 2 - 1) * 0.004);
		const samples = buffer.getChannelData(0);

		for (let index = 0; index < CRACKLES; index += 1) {
			samples[Math.floor(Math.random() * samples.length)] = (Math.random() - 0.5) * 0.35;
		}

		const record = new AudioBufferSourceNode(this.audio, { buffer, loop: true });

		record.connect(output);
		record.start();
	}
}
