import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { createMemo, createSignal, For, onCleanup, onSettled, Show } from 'solid-js';

import { Button } from '~/ui';
import { SpeakerIcon } from '~/ui/icons';

import { Field, Range } from './parts';
import { recordMicrophone, samplesIn, type Recording } from './sound-audio';
import { soundFile, type SoundFile } from './sound-pack';
import {
	cutOut,
	longestSound,
	outline,
	SAMPLE_RATE,
	wavFile,
	withoutSilence,
	type Cut,
} from './sound-samples';

export type EditedSound = { sound: string; label: string; file?: SoundFile };
type SoundEditorProps = {
	edited: EditedSound;
	onPlay: (url: string, ended: () => void) => void;
	onUse: (file: SoundFile) => void;
	onClose: () => void;
};
type Samples = Float32Array<ArrayBuffer>;

const BARS = 120;
const BAR_HEIGHT = 40;
const STEP = 0.01;
const QUIETEST = 0.01;
const SHORTEST = SAMPLE_RATE / 20;
const NOTHING: Samples = new Float32Array(0);

function seconds(samples: number): number {
	return samples / SAMPLE_RATE;
}

/**
 * Records a sound or cuts one of the pack's.
 * @param props The sound, how to play one, and what to do with the result.
 * @returns The dialog.
 */
export function SoundEditor(props: SoundEditorProps) {
	const [samples, setSamples] = createSignal<Samples>(NOTHING);
	const [cut, setCut] = createSignal<Cut>({ from: 0, to: 0 });
	const [recording, setRecording] = createSignal(false);
	const [line, setLine] = createSignal('');
	const limit = () => longestSound(props.edited.sound) * SAMPLE_RATE;
	const bars = createMemo(() => {
		const heights = outline(samples(), BARS);
		const tallest = Math.max(QUIETEST, ...heights);

		return heights.map((height) => height / tallest);
	});
	let running: Recording | undefined;
	let stopSoon: ReturnType<typeof setTimeout> | undefined;
	let closed = false;

	function show(sound: Samples, part: Cut) {
		setSamples(sound);
		setCut({ from: part.from, to: Math.min(part.to, part.from + limit()) });
	}

	async function open(file: SoundFile) {
		try {
			const sound = await samplesIn(file.bytes);

			show(sound, { from: 0, to: sound.length });
		} catch {
			setLine("This browser can't read that sound. Record a new one instead.");
		}
	}

	async function record() {
		setLine('');

		try {
			const started = await recordMicrophone();

			if (closed) {
				void started.stop();

				return;
			}

			running = started;
			setRecording(true);
			stopSoon = setTimeout(() => void stop(), seconds(limit()) * 1000);
		} catch (failure) {
			setLine((failure as Error).message);
		}
	}

	async function stop() {
		const ending = running;

		clearTimeout(stopSoon);
		running = undefined;
		setRecording(false);

		try {
			const sound = await ending?.stop();

			if (sound) {
				show(sound, withoutSilence(sound));
			}
		} catch {
			setLine("The recording couldn't be read. Try again.");
		}
	}

	function made(): SoundFile {
		return soundFile('wav', wavFile(cutOut(samples(), cut())));
	}

	function play() {
		const { url } = made();

		props.onPlay(url, () => URL.revokeObjectURL(url));
	}

	function start(value: number) {
		const { to } = cut();
		const from = Math.max(0, Math.min(Math.round(value * SAMPLE_RATE), to - SHORTEST));

		setCut({ from, to: Math.min(to, from + limit()) });
	}

	function end(value: number) {
		const { from } = cut();
		const to = Math.min(
			samples().length,
			Math.max(Math.round(value * SAMPLE_RATE), from + SHORTEST),
		);

		setCut({ from: Math.max(from, to - limit()), to });
	}

	onSettled(() => {
		const { file } = props.edited;

		if (file) {
			void open(file);
		}
	});
	onCleanup(() => {
		closed = true;
		clearTimeout(stopSoon);
		void running?.stop().catch(() => undefined);
	});

	return (
		<Dialog open onOpenChange={() => props.onClose()}>
			<DialogBackdrop />
			<DialogContent class='pg-project'>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>{props.edited.label}</DialogTitle>
				</header>
				<Show when={samples().length > 0}>
					<svg
						class='sound-wave'
						viewBox={`0 0 ${BARS} ${BAR_HEIGHT}`}
						preserveAspectRatio='none'
						aria-hidden='true'
					>
						<For each={bars()}>
							{(height, place) => {
								const at = () => (place() / BARS) * samples().length;
								const tall = Math.max(1, height * BAR_HEIGHT);

								return (
									<rect
										class={at() < cut().from || at() >= cut().to ? 'cut' : ''}
										x={place() + 0.2}
										y={(BAR_HEIGHT - tall) / 2}
										width={0.6}
										height={tall}
									/>
								);
							}}
						</For>
					</svg>
					<Field label='Start'>
						<Range
							label='Start'
							max={seconds(samples().length)}
							step={STEP}
							value={seconds(cut().from)}
							onChange={start}
						/>
					</Field>
					<Field label='End'>
						<Range
							label='End'
							max={seconds(samples().length)}
							step={STEP}
							value={seconds(cut().to)}
							onChange={end}
						/>
					</Field>
				</Show>
				<p class='builder-meta' role='status'>
					<Show
						when={line()}
						fallback={
							recording()
								? `Recording, up to ${seconds(limit())} seconds…`
								: samples().length > 0
									? `${seconds(cut().to - cut().from).toFixed(2)} seconds`
									: `Up to ${seconds(limit())} seconds from your microphone. Silence at the start and end is cut.`
						}
					>
						{line()}
					</Show>
				</p>
				<div class='sound-styles'>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => void (recording() ? stop() : record())}
					>
						{recording() ? 'Stop' : samples().length > 0 ? 'Record again' : 'Record'}
					</Button>
					<Show when={samples().length > 0}>
						<Button variant='secondary' size='sm' onClick={play}>
							<SpeakerIcon />
							<span>Play</span>
						</Button>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => show(samples(), withoutSilence(samples()))}
						>
							Cut silence
						</Button>
					</Show>
				</div>
				<footer class='pg-project-foot na-foot'>
					<Button variant='secondary' size='sm' onClick={() => props.onClose()}>
						Cancel
					</Button>
					<Button
						variant='primary'
						size='sm'
						disabled={samples().length === 0 || recording()}
						onClick={() => props.onUse(made())}
					>
						Use it
					</Button>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
