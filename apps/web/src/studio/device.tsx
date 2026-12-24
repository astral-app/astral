import { For, Show, createEffect, createSignal, onSettled } from 'solid-js';
import { hudShown, setHudShown } from './sim/perf-hud';
import { ThemeVersions } from './builders/theme-versions';
import type { Version } from './workspace/history';
import { CompareDialog } from './sim/compare-dialog';
import { gpuDrawing } from './sim/gpu-mode';
import { LayersDialog } from './sim/layers-dialog';

import { Segmented, Tooltip } from '~/ui';
import { RestartIcon } from '~/ui/icons';

import type { PhonePlatform, Session } from './session';
import type { Studio } from './studio';

import { Conditions } from './conditions';
import { arranging, inspecting, setArranging, setInspecting } from './sim/inspecting';
import { createHint } from './commands';
import { APP_THEMES, type AppTheme } from './colors';
import { Phone } from './phone';
import { MirrorView } from './mirror-view';
import { HeldOffline, Unsupported, UnusedPermissions } from './unsupported';
import { frameSize, type PhoneSize } from './phone-size';
import { KEYS } from './keys';
import type { Buzz } from './phone-control';

type DeviceProps = {
	session: Session;
	studio: Studio;
	popOut: () => void;
	tryOnPhone: () => void;
	versions: Version[];
	restoreVersion: (source: string) => void;
	reveal: (line: number) => void;
};

// Below this the phone's text stops being readable; the column scrolls instead.
const APP_THEME_LABELS: Record<AppTheme, string> = {
	dark: 'Dark',
	onyx: 'Onyx',
	light: 'Light',
	ash: 'Ash',
};

const PLATFORMS: readonly PhonePlatform[] = ['ios', 'android'];

function platformNamed(value: string): PhonePlatform {
	return PLATFORMS.find((platform) => platform === value) ?? 'ios';
}

const GRADIENT_CHOICE = 'gradient:';

const SHAKE_STEP_MS = 50;
const SHAKE_MIN_PX = 1;
const SHAKE_RANGE_PX = 3;

function shake(element: HTMLElement | undefined, buzz: Buzz) {
	const reach = SHAKE_MIN_PX + SHAKE_RANGE_PX * Math.min(1, Math.max(0, buzz.intensity));

	element?.animate(
		[
			{ translate: '0 0' },
			{ translate: `${reach}px 0` },
			{ translate: `-${reach}px 0` },
			{ translate: '0 0' },
		],
		{
			duration: SHAKE_STEP_MS,
			iterations: Math.max(1, Math.round(buzz.duration / SHAKE_STEP_MS)),
		},
	);
}

/**
 * Reads the name of an app theme.
 * @param value The name.
 * @returns The theme, or the dark one when there is none of that name.
 */
export function appThemeNamed(value: string): AppTheme {
	return APP_THEMES.find((theme) => theme === value) ?? 'dark';
}

function themeChoice(studio: Studio): string {
	const gradient = studio.gradient;

	return gradient ? `${GRADIENT_CHOICE}${gradient.id}` : studio.appTheme;
}

function showThemeChoice(studio: Studio, value: string): Promise<void> {
	const id = value.startsWith(GRADIENT_CHOICE) ? value.slice(GRADIENT_CHOICE.length) : undefined;
	const preset = id ? studio.gradients.find((gradient) => gradient.id === id) : undefined;

	return preset ? studio.showGradient(preset) : studio.showAppTheme(appThemeNamed(value));
}

const MIN_SCALE = 0.25;
// Past this the phone looks blown up rather than full size.
const MAX_SCALE = 1.25;

/** The phone screens a tab bar switches between. */
export const SCREENS = [
	{ value: 'chat', label: 'Chat' },
	{ value: 'members', label: 'Members' },
	{ value: 'profile', label: 'Profile' },
	{ value: 'settings', label: 'Settings' },
];
/** Further captured Discord screens, picked from a menu beside the tab bar. */
export const MORE_SCREENS = [
	{ value: 'menu', label: 'Message menu' },
	{ value: 'emoji', label: 'Emoji picker' },
	{ value: 'search', label: 'Search' },
	{ value: 'servers', label: 'Server list' },
	{ value: 'dms', label: 'Direct messages' },
	{ value: 'notifications', label: 'Notifications' },
	{ value: 'you', label: 'Your profile' },
	{ value: 'voice', label: 'Voice channel' },
];
/** The screens while building an icon pack, which adds its preview. */
export const ICON_SCREENS = [...SCREENS, { value: 'icons', label: 'Icons' }];

/**
 * The phone column: which screen shows, Restart, and the phone scaled to fill the column.
 * @param props The session and the studio the phone draws with.
 * @returns The column.
 */
export function Device(props: DeviceProps) {
	const [room, setRoom] = createSignal<PhoneSize>();
	const [compareOpen, setCompareOpen] = createSignal(false);
	const [layersOpen, setLayersOpen] = createSignal(false);
	const restartLabel = () => (props.studio.mode === 'plugin' ? 'Restart' : 'Reload preview');
	const scale = () => {
		const { width, height } = frameSize(props.session.platform, props.session.shape);
		const { width: roomWidth, height: roomHeight } = room() ?? { width, height };
		const sharedWidth = props.session.phoneDirect ? roomWidth / 2 : roomWidth;

		return Math.max(MIN_SCALE, Math.min(MAX_SCALE, sharedWidth / width, roomHeight / height));
	};
	const phoneHeight = () =>
		frameSize(props.session.platform, props.session.shape).height * scale();
	const hint = createHint();
	let stage: HTMLElement | undefined;
	let fit: HTMLElement | undefined;

	createEffect(
		() => props.session.control.buzz,
		(buzz) => {
			if (buzz) {
				shake(fit, buzz);
			}
		},
	);
	let capturePicker: HTMLInputElement | undefined;

	async function openPicked(event: Event & { currentTarget: HTMLInputElement }) {
		const file = event.currentTarget.files?.[0];

		event.currentTarget.value = '';

		if (!file) {
			return;
		}

		try {
			await props.session.control.openCapture(new Uint8Array(await file.arrayBuffer()));
		} catch (error) {
			props.session.deviceNotice = `Could not open ${file.name}: ${error instanceof Error ? error.message : String(error)}`;
		}
	}

	onSettled(() => {
		if (!stage) {
			return;
		}

		const observer = new ResizeObserver(([entry]) => setRoom(entry.contentRect));

		observer.observe(stage);

		return () => observer.disconnect();
	});

	return (
		<section class='device' aria-label='Phone'>
			<div class='device-bar'>
				<Segmented
					class='pg-seg'
					aria-label='Screen'
					options={props.studio.mode === 'icon-pack' ? ICON_SCREENS : SCREENS}
					value={props.session.route.split('/')[0]}
					onValueChange={(route) => route && props.session.navigate(route)}
				/>
				<select
					class='pg-input device-more'
					aria-label='More screens'
					value={
						props.session.route === 'capture' ||
						MORE_SCREENS.some((screen) => screen.value === props.session.route)
							? props.session.route
							: ''
					}
					onChange={(event) => {
						const next = event.currentTarget.value;

						if (next === 'open') {
							event.currentTarget.value = '';
							capturePicker?.click();
						} else if (next) {
							props.session.navigate(next);
						}
					}}
				>
					<option value=''>More…</option>
					<For each={MORE_SCREENS}>
						{(screen) => <option value={screen.value}>{screen.label}</option>}
					</For>
					<Show when={props.session.route === 'capture'}>
						<option value='capture'>Opened capture</option>
					</Show>
					<option value='open'>Open capture…</option>
				</select>
				<input
					ref={(element) => (capturePicker = element)}
					type='file'
					accept='.bin,application/octet-stream'
					aria-label='Open a captured screen'
					hidden
					onChange={(event) => void openPicked(event)}
				/>
				<select
					class='pg-input device-platform'
					aria-label='Phone platform'
					value={props.session.platform}
					onChange={(event) => {
						props.session.platform = platformNamed(event.currentTarget.value);
						props.session.reset();
						void props.studio.showPlatform(props.session.platform);
					}}
				>
					<option value='ios'>iPhone</option>
					<option value='android'>Android</option>
				</select>
				<Conditions session={props.session} plugin={props.studio.mode === 'plugin'} />
				<button
					type='button'
					class='pg-input device-coverage'
					aria-pressed={hudShown() ? 'true' : 'false'}
					title='Frame rate, frame times and how much each phone frame changes'
					onClick={() => setHudShown(!hudShown())}
				>
					Performance
				</button>
				<button
					type='button'
					class='pg-input device-coverage'
					title='Lists what differs between the paired phone and the simulator'
					onClick={() => setCompareOpen(true)}
				>
					Compare
				</button>
				<CompareDialog
					session={props.session}
					open={compareOpen()}
					onOpenChange={setCompareOpen}
				/>
				<Show when={gpuDrawing()}>
					<button
						type='button'
						class='pg-input device-coverage'
						title='Pulls the screen apart to show its layers, overlaps and wasted drawing'
						onClick={() => setLayersOpen(true)}
					>
						Layers
					</button>
					<LayersDialog open={layersOpen()} onOpenChange={setLayersOpen} />
				</Show>
				<Show when={props.studio.mode === 'theme'}>
					<ThemeVersions versions={props.versions} restore={props.restoreVersion} />
				</Show>
				<Show when={props.studio.mode === 'theme'}>
					<button
						type='button'
						class='pg-input device-coverage'
						aria-pressed={props.studio.coverage ? 'true' : 'false'}
						title='Paint the colours this theme leaves unchanged in magenta'
						onClick={() => (props.studio.coverage = !props.studio.coverage)}
					>
						Unthemed: {props.studio.unthemedCount}
					</button>
				</Show>
				<select
					class='pg-input device-app-theme'
					aria-label='Discord app theme'
					value={themeChoice(props.studio)}
					onChange={(event) =>
						void showThemeChoice(props.studio, event.currentTarget.value)
					}
				>
					<For each={APP_THEMES}>
						{(theme) => <option value={theme}>{APP_THEME_LABELS[theme]}</option>}
					</For>
					<Show when={props.studio.gradients.length > 0}>
						<optgroup label='Nitro gradients'>
							<For each={props.studio.gradients}>
								{(preset) => (
									<option value={`${GRADIENT_CHOICE}${preset.id}`}>
										{preset.name}
									</option>
								)}
							</For>
						</optgroup>
					</Show>
				</select>
				<Tooltip
					class='pg-icon-button device-restart'
					label={hint(restartLabel(), KEYS.run)}
					side='bottom'
					aria-label={restartLabel()}
					disabled={!props.session.ready}
					onClick={() => props.session.reset()}
				>
					<RestartIcon />
				</Tooltip>
				<Tooltip
					class={['pg-icon-button device-inspect', { active: inspecting() }]}
					label='Why is this here? Click anything on the phone'
					side='bottom'
					aria-label='Inspect the phone'
					aria-pressed={inspecting() ? 'true' : 'false'}
					onClick={() => {
						setArranging(false);
						setInspecting(!inspecting());
					}}
				>
					<svg viewBox='0 0 16 16' aria-hidden='true'>
						<path d='M7 13H3.5A1.5 1.5 0 0 1 2 11.5v-8A1.5 1.5 0 0 1 3.5 2h9A1.5 1.5 0 0 1 14 3.5V7M8 8l2 6 1.2-2.8L14 10z' />
					</svg>
				</Tooltip>
				<Show when={props.studio.mode === 'plugin'}>
					<Tooltip
						class={['pg-icon-button device-arrange', { active: arranging() }]}
						label='Move and resize what your plugin adds'
						side='bottom'
						aria-label='Arrange elements'
						aria-pressed={arranging() ? 'true' : 'false'}
						onClick={() => {
							setInspecting(false);
							setArranging(!arranging());
						}}
					>
						<svg viewBox='0 0 16 16' aria-hidden='true'>
							<path d='M8 2v12M2 8h12M6 4l2-2 2 2M6 12l2 2 2-2M4 6 2 8l2 2M12 6l2 2-2 2' />
						</svg>
					</Tooltip>
				</Show>
				<Tooltip
					class='pg-icon-button device-popout'
					label={hint('Pop out phone', KEYS.popout)}
					side='bottom'
					aria-label='Pop out phone'
					onClick={() => props.popOut()}
				>
					<svg viewBox='0 0 16 16' aria-hidden='true'>
						<path d='M9 2.5h4.5V7M13.5 2.5 8 8M6.5 3.5h-3v9h9v-3' />
					</svg>
				</Tooltip>
			</div>
			<Show when={props.studio.mode === 'plugin'}>
				<HeldOffline session={props.session} />
				<Unsupported session={props.session} tryOnPhone={props.tryOnPhone} />
				<UnusedPermissions session={props.session} />
			</Show>
			<div class='device-stage' ref={(element) => (stage = element)}>
				<div
					class='device-fit'
					ref={(element) => (fit = element)}
					style={{ zoom: String(scale()) }}
				>
					<Phone session={props.session} studio={props.studio} />
				</div>
				<Show when={props.session.phoneDirect}>
					<MirrorView
						session={props.session}
						height={phoneHeight()}
						reveal={props.reveal}
					/>
				</Show>
			</div>
		</section>
	);
}
