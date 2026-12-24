import './sound.css';

import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { Show, createEffect, onSettled } from 'solid-js';

import { Switch } from '~/ui';
import { SpeakerIcon, SpeakerOffIcon } from '~/ui/icons';

import { Player } from './player';
import { type Track, isChristmas, loudness, setSound, sound } from './sound-mode';

type TrackRowProps = { track: Track; label: string; description: string };

function TrackRow(props: TrackRowProps) {
	const choice = () => sound()[props.track];

	return (
		<div class='sound-track'>
			<Switch
				label={props.label}
				description={props.description}
				checked={choice().on}
				onCheckedChange={(on: boolean) => setSound(props.track, { on })}
			/>
			<input
				type='range'
				min='0'
				max='1'
				step='0.01'
				aria-label={`${props.label} volume`}
				disabled={!choice().on}
				value={choice().volume}
				onInput={(event) =>
					setSound(props.track, { volume: event.currentTarget.valueAsNumber })
				}
			/>
		</div>
	);
}

/**
 * Plays the studio's lo-fi music and, at Christmas, its chimes, with a switch and a volume for each.
 * @returns The button and its popover.
 */
export function SoundButton() {
	const volumes = () => ({ music: loudness('music'), chimes: loudness('chimes') });
	const silent = () => volumes().music === 0 && volumes().chimes === 0;
	let player: Player | undefined;

	onSettled(() => {
		player = new Player();
		player.setVolumes(volumes());

		return () => player?.close();
	});
	createEffect(volumes, (next) => player?.setVolumes(next));

	return (
		<Popover>
			<PopoverTrigger class='pg-icon-button' aria-label='Music and sounds'>
				<Show when={silent()} fallback={<SpeakerIcon />}>
					<SpeakerOffIcon />
				</Show>
			</PopoverTrigger>
			<PopoverContent class='sound-panel' side='bottom' align='end' sideOffset={8}>
				<TrackRow
					track='music'
					label='Lo-fi music'
					description='Played by your browser, never the same twice'
				/>
				<Show when={isChristmas(new Date())}>
					<TrackRow
						track='chimes'
						label='Christmas chimes'
						description='Until 6 January'
					/>
				</Show>
			</PopoverContent>
		</Popover>
	);
}
