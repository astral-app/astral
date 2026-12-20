import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { Show, createSignal } from 'solid-js';

import type { Version } from '~/studio/workspace/history';
import { Button } from '~/ui';
import { setScrubbedTheme, versionAt } from '~/studio/sim/theme-scrub';

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/**
 * A scrubber over the theme's saved versions that puts each on the phone while it is dragged.
 * @param props The saved versions, newest first, and how to make one the current theme.
 * @returns The control.
 */
export function ThemeVersions(props: { versions: Version[]; restore: (source: string) => void }) {
	const [open, setOpen] = createSignal(false);
	const [position, setPosition] = createSignal(0);
	const shown = () => versionAt(props.versions, position());

	function opened(next: boolean) {
		setOpen(next);
		setPosition(props.versions.length);
		setScrubbedTheme(null);
	}

	function scrub(next: number) {
		setPosition(next);
		setScrubbedTheme(versionAt(props.versions, next)?.source ?? null);
	}

	function restore() {
		const version = shown();

		if (version) {
			props.restore(version.source);
			opened(false);
		}
	}

	return (
		<Popover open={open()} onOpenChange={opened}>
			<PopoverTrigger
				class='pg-input device-coverage'
				title='Scrub through the saved versions of this theme on the phone'
			>
				Versions
			</PopoverTrigger>
			<PopoverContent
				class='conditions theme-versions'
				side='bottom'
				align='center'
				sideOffset={8}
			>
				<Show
					when={props.versions.length > 0}
					fallback={
						<p class='console-muted'>
							Versions are kept as you save, at most one every five minutes. None yet.
						</p>
					}
				>
					<label class='conditions-row'>
						<span>{shown() ? TIME.format(shown()?.at) : 'Now'}</span>
						<input
							type='range'
							min={0}
							max={props.versions.length}
							step={1}
							value={position()}
							aria-label='Theme version'
							onInput={(event) => scrub(Number(event.currentTarget.value))}
						/>
					</label>
					<p class='console-muted'>
						{props.versions.length - position() === 0
							? 'The theme as you are editing it.'
							: `${props.versions.length - position()} versions back.`}
					</p>
					<div class='console-row'>
						<Button
							variant='secondary'
							size='sm'
							disabled={!shown()}
							onClick={() => scrub(props.versions.length)}
						>
							Back to now
						</Button>
						<Button variant='secondary' size='sm' disabled={!shown()} onClick={restore}>
							Restore this version
						</Button>
					</div>
				</Show>
			</PopoverContent>
		</Popover>
	);
}
