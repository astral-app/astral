import './builders.css';

import { createSignal, For, Show } from 'solid-js';

import { soundLabel } from '~/addons/discord-sounds';
import { soundStyles, type Sound } from '~/studio/engine/tools';
import { Button } from '~/ui';
import { SpeakerIcon } from '~/ui/icons';

import { evenSounds } from './even-sounds';
import { makeSound } from './made-sounds';
import { pickFiles } from './icon-pack';
import { Details, Field, Range, Section } from './parts';
import { edit } from './editable';
import { SoundEditor, type EditedSound } from './sound-editor';
import { SoundMaker } from './sound-maker';
import {
	DISCORD_SOUNDS,
	SOUND_EXTENSIONS,
	soundFile,
	type SoundName,
	type SoundPack,
} from './sound-pack';

export type SoundPackBuilderProps = { pack: SoundPack };

const ACCEPT = SOUND_EXTENSIONS.map((extension) => `.${extension}`).join(',');
const ORIGINAL_SOUNDS: ReadonlySet<string> = new Set([
	'message1',
	'mute',
	'unmute',
	'deafen',
	'undeafen',
	'ptt_start',
	'ptt_stop',
	'user_join',
	'user_leave',
	'disconnect',
	'stream_started',
	'stream_ended',
	'call_ringing',
]);

function playable(pack: SoundPack, sound: SoundName): string | undefined {
	const uploaded = pack.sounds[sound];

	if (uploaded) {
		return uploaded.url;
	}

	return ORIGINAL_SOUNDS.has(sound) ? `/discord-assets/sounds/${sound}.mp3` : undefined;
}

/**
 * The sound pack form: details, the pack's volume, then an upload and a play button per Discord sound.
 * @param props The sound pack, a store made by `editable`.
 * @returns The builder.
 */
export function SoundPackBuilder(props: SoundPackBuilderProps) {
	const [playing, setPlaying] = createSignal<SoundName | ''>('');
	const [made, setMade] = createSignal<Sound>(soundStyles()[0].sound);
	const [edited, setEdited] = createSignal<EditedSound | undefined>();
	const [line, setLine] = createSignal('');
	let player: HTMLAudioElement | undefined;

	function start(url: string, ended: () => void) {
		player?.pause();
		player = new Audio(url);
		player.volume = props.pack.volume;
		player.addEventListener('ended', ended);
		void player.play().catch(ended);
	}

	function play(sound: SoundName) {
		const url = playable(props.pack, sound);

		if (!url || playing() === sound) {
			player?.pause();
			setPlaying('');

			return;
		}

		start(url, () => setPlaying(''));
		setPlaying(sound);
	}

	function playMade() {
		const { url } = makeSound(made(), 'message1');

		setPlaying('');
		start(url, () => URL.revokeObjectURL(url));
	}

	function make(sound: SoundName) {
		edit(props.pack, (pack) => (pack.sounds[sound] = makeSound(made(), sound)));
	}

	function putAll(sounds: SoundPack['sounds']) {
		for (const sound of Object.keys(sounds) as SoundName[]) {
			const previous = props.pack.sounds[sound];

			if (previous) {
				URL.revokeObjectURL(previous.url);
			}
		}

		edit(props.pack, (pack) => Object.assign(pack.sounds, sounds));
	}

	async function evenOut() {
		setLine('Listening to every sound…');

		const { sounds, unread } = await evenSounds(props.pack);
		const count = Object.keys(sounds).length;

		putAll(sounds);
		setLine(
			`${count === 0 ? 'They were already about as loud as each other.' : `Changed ${count} of them.`}${unread.length > 0 ? ` This browser couldn't read ${unread.map(soundLabel).join(', ')}.` : ''}`,
		);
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
			<SoundMaker pack={props.pack} sound={made()} onChange={setMade} onPlay={playMade} />
			<Section
				title='Sounds'
				help="Make one from the sound above, record one, or upload an mp3, m4a, wav, caf or aac for any sound. Sounds you leave out keep Discord's."
				meta={`${replaced()} of ${DISCORD_SOUNDS.length}`}
				wide
			>
				<div class='sound-styles'>
					<Button
						variant='secondary'
						size='sm'
						disabled={replaced() < 2}
						onClick={() => void evenOut()}
					>
						Make them equally loud
					</Button>
					<span class='builder-meta' role='status'>
						{line()}
					</span>
				</div>
				<div class='sound-rows'>
					<For each={DISCORD_SOUNDS}>
						{(entry) => (
							<div class='sound-row'>
								<span class='builder-label'>
									{entry.label} <span class='builder-meta'>{entry.sound}</span>
								</span>
								<span class='sound-actions'>
									<Show when={playable(props.pack, entry.sound)}>
										<Button
											class={
												playing() === entry.sound
													? 'builder-add playing'
													: 'builder-add'
											}
											variant='secondary'
											size='sm'
											aria-label={`${playing() === entry.sound ? 'Stop' : 'Play'} ${props.pack.sounds[entry.sound] ? '' : "Discord's "}${entry.label}`}
											onClick={() => play(entry.sound)}
										>
											<SpeakerIcon />
										</Button>
									</Show>
									<Show when={!props.pack.sounds[entry.sound]}>
										<Button
											class='builder-add'
											variant='secondary'
											size='sm'
											aria-label={`Make ${entry.label}`}
											onClick={() => make(entry.sound)}
										>
											Make
										</Button>
									</Show>
									<Button
										class='builder-add'
										variant='secondary'
										size='sm'
										aria-label={`${props.pack.sounds[entry.sound] ? 'Cut' : 'Record'} ${entry.label}`}
										onClick={() =>
											setEdited({
												...entry,
												file: props.pack.sounds[entry.sound],
											})
										}
									>
										{props.pack.sounds[entry.sound] ? 'Cut' : 'Record'}
									</Button>
									<Button
										class='builder-add'
										variant='secondary'
										size='sm'
										onClick={() => toggleFile(entry.sound)}
									>
										{props.pack.sounds[entry.sound] ? 'Remove' : 'Upload'}
									</Button>
								</span>
							</div>
						)}
					</For>
				</div>
			</Section>
			<Show when={edited()}>
				{(entry) => (
					<SoundEditor
						edited={entry()}
						onPlay={(url, ended) => {
							setPlaying('');
							start(url, ended);
						}}
						onUse={(file) => {
							putAll({ [entry().sound]: file });
							setEdited(undefined);
						}}
						onClose={() => setEdited(undefined)}
					/>
				)}
			</Show>
		</>
	);
}
