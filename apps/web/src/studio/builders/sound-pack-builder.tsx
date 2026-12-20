import './builders.css';

import { createSignal, For, Show } from 'solid-js';

import { Button } from '~/ui';
import { SpeakerIcon } from '~/ui/icons';

import { pickFiles } from './icon-pack';
import { Details, Field, Range, Section } from './parts';
import { edit } from './editable';
import {
	DISCORD_SOUNDS,
	SOUND_EXTENSIONS,
	soundFile,
	type SoundName,
	type SoundPack,
} from './sound-pack';

export type SoundPackBuilderProps = { pack: SoundPack };

const ACCEPT = SOUND_EXTENSIONS.map((extension) => `.${extension}`).join(',');

/**
 * The sound pack form: details, the pack's volume, then an upload and a play button per Discord sound.
 * @param props The sound pack, a store made by `editable`.
 * @returns The builder.
 */
export function SoundPackBuilder(props: SoundPackBuilderProps) {
	const [playing, setPlaying] = createSignal<SoundName | ''>('');
	let player: HTMLAudioElement | undefined;

	function play(sound: SoundName) {
		const file = props.pack.sounds[sound];

		if (!file) {
			return;
		}

		player?.pause();
		player = new Audio(file.url);
		player.volume = props.pack.volume;
		player.addEventListener('ended', () => setPlaying(''));
		setPlaying(sound);
		void player.play().catch(() => setPlaying(''));
	}

	async function toggleFile(sound: SoundName) {
		const current = props.pack.sounds[sound];

		if (current) {
			URL.revokeObjectURL(current.url);
			edit(props.pack, (pack) => delete pack.sounds[sound]);

			return;
		}

		const [file] = await pickFiles(ACCEPT, false);
		const extension = file?.name.split('.').at(-1)?.toLowerCase() ?? '';

		if (!file || !SOUND_EXTENSIONS.some((known) => known === extension)) {
			return;
		}

		const bytes = new Uint8Array(await file.arrayBuffer());

		edit(props.pack, (pack) => (pack.sounds[sound] = soundFile(extension, bytes)));
	}

	const replaced = () => DISCORD_SOUNDS.filter(({ sound }) => props.pack.sounds[sound]).length;

	return (
		<>
			<Details addon={props.pack} />
			<Section title='Volume' help="How loud the pack's sounds play, from silent to full.">
				<Field label='Volume'>
					<Range
						label='Volume'
						reset={1}
						value={props.pack.volume}
						onChange={(value) => edit(props.pack, (pack) => (pack.volume = value))}
					/>
				</Field>
			</Section>
			<Section
				title='Sounds'
				help="Upload an mp3, m4a, wav, caf or aac for any sound. Sounds you leave out keep Discord's."
				meta={`${replaced()} of ${DISCORD_SOUNDS.length}`}
				wide
			>
				<div class='sound-rows'>
					<For each={DISCORD_SOUNDS}>
						{(entry) => (
							<div class='sound-row'>
								<span class='builder-label'>
									{entry.label} <span class='builder-meta'>{entry.sound}</span>
								</span>
								<Show when={props.pack.sounds[entry.sound]}>
									<Button
										class={
											playing() === entry.sound
												? 'builder-add playing'
												: 'builder-add'
										}
										variant='secondary'
										size='sm'
										aria-label={`Play ${entry.label}`}
										onClick={() => play(entry.sound)}
									>
										<SpeakerIcon />
									</Button>
								</Show>
								<Button
									class='builder-add'
									variant='secondary'
									size='sm'
									onClick={() => toggleFile(entry.sound)}
								>
									{props.pack.sounds[entry.sound] ? 'Remove' : 'Upload'}
								</Button>
							</div>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}
