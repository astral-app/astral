import { For, onCleanup } from 'solid-js';

import { soundStyles, surpriseSound, type Sound } from '~/studio/engine/tools';
import { Button } from '~/ui';
import { SpeakerIcon } from '~/ui/icons';

import { edit } from './editable';
import { Field, Range, Section } from './parts';
import { fillPack, soundsToMake } from './made-sounds';
import type { SoundPack } from './sound-pack';

type SoundMakerProps = {
	pack: SoundPack;
	sound: Sound;
	onChange: (sound: Sound) => void;
	onPlay: () => void;
};
type ChoiceProps<T extends string> = {
	label: string;
	value: T;
	choices: Record<T, string>;
	onChange: (value: T) => void;
};
type SliderName = 'pitch' | 'length' | 'brightness' | 'echo' | 'slide';

const PLAY_AFTER_MS = 200;
const SEEDS = 2 ** 31;
const VOICES: Record<Sound['voice'], string> = {
	Soft: 'Soft',
	Bell: 'Bell',
	Wood: 'Wood',
	Glass: 'Glass',
	Retro: 'Retro game',
};
const TUNES: Record<Sound['tune'], string> = {
	Single: 'One note',
	Rise: 'Going up',
	Fall: 'Going down',
	Bounce: 'Up and back',
	Chord: 'Chord',
};
const SLIDERS: { name: SliderName; label: string; min?: number }[] = [
	{ name: 'pitch', label: 'Pitch' },
	{ name: 'length', label: 'Length' },
	{ name: 'brightness', label: 'Brightness' },
	{ name: 'echo', label: 'Echo' },
	{ name: 'slide', label: 'Slide', min: -1 },
];

function Choice<T extends string>(props: ChoiceProps<T>) {
	return (
		<Field label={props.label}>
			<select
				class='builder-input'
				aria-label={props.label}
				value={props.value}
				onChange={(event) => props.onChange(event.currentTarget.value as T)}
			>
				<For each={Object.entries<string>(props.choices)}>
					{([value, label]) => (
						<option value={value} selected={value === props.value}>
							{label}
						</option>
					)}
				</For>
			</select>
		</Field>
	);
}

/**
 * Designs a sound from a few sliders and fills the pack with variations of it.
 * @param props The pack, the sound being designed, and what to do when it changes or should play.
 * @returns The section.
 */
export function SoundMaker(props: SoundMakerProps) {
	let playSoon: ReturnType<typeof setTimeout> | undefined;

	function change(sound: Sound) {
		props.onChange(sound);
		clearTimeout(playSoon);
		playSoon = setTimeout(() => props.onPlay(), PLAY_AFTER_MS);
	}

	const set = (part: Partial<Sound>) => change({ ...props.sound, ...part });

	onCleanup(() => clearTimeout(playSoon));

	return (
		<Section
			title='Make sounds'
			help='Start from a style or a surprise, shape it, then make the whole pack from it. Every sound gets its own variation, and files you uploaded stay.'
			wide
		>
			<div class='sound-styles'>
				<For each={soundStyles()}>
					{(style) => (
						<Button variant='secondary' size='sm' onClick={() => change(style.sound)}>
							{style.name}
						</Button>
					)}
				</For>
				<Button
					variant='secondary'
					size='sm'
					onClick={() => change(surpriseSound(Math.floor(Math.random() * SEEDS)))}
				>
					Surprise me
				</Button>
			</div>
			<div class='sound-sliders'>
				<Choice
					label='Voice'
					value={props.sound.voice}
					choices={VOICES}
					onChange={(voice) => set({ voice })}
				/>
				<Choice
					label='Tune'
					value={props.sound.tune}
					choices={TUNES}
					onChange={(tune) => set({ tune })}
				/>
				<For each={SLIDERS}>
					{(slider) => (
						<Field label={slider.label}>
							<Range
								label={slider.label}
								min={slider.min}
								value={props.sound[slider.name]}
								onChange={(value) => set({ [slider.name]: value })}
							/>
						</Field>
					)}
				</For>
			</div>
			<div class='sound-styles'>
				<Button variant='secondary' size='sm' onClick={() => props.onPlay()}>
					<SpeakerIcon />
					<span>Play</span>
				</Button>
				<Button
					variant='primary'
					size='sm'
					disabled={soundsToMake(props.pack).length === 0}
					onClick={() => edit(props.pack, (pack) => fillPack(pack, props.sound))}
				>
					Make {soundsToMake(props.pack).length} sounds
				</Button>
			</div>
		</Section>
	);
}
