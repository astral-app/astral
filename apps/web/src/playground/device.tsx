import { For, Show, createSignal, onSettled } from 'solid-js';

import { Segmented, Tooltip } from '~/ui';
import { RestartIcon } from '~/ui/icons';

import type { NetworkMode, PhonePlatform, Session } from './session';
import type { Studio } from './studio';

import { DISCORD_ZONES, phoneZone, setPhoneZone } from './discord-data/zones';
import { DEFAULT_LOCALE, setDiscordLocale } from './discord-strings/strings';
import { DISCORD_LOCALES } from './discord-strings/locales';
import { createHint } from './commands';
import { APP_THEMES, type AppTheme } from './colors';
import { Phone } from './phone';
import { frameSize, type PhoneSize } from './phone-size';
import { KEYS } from './keys';

type DeviceProps = { session: Session; studio: Studio; popOut: () => void };

// Below this the phone's text stops being readable; the column scrolls instead.
const APP_THEME_LABELS: Record<AppTheme, string> = {
	dark: 'Dark',
	onyx: 'Onyx',
	light: 'Light',
	ash: 'Ash',
};

const NETWORK_MODES: readonly NetworkMode[] = ['online', 'slow', 'offline'];
const PLATFORMS: readonly PhonePlatform[] = ['ios', 'android'];

function platformNamed(value: string): PhonePlatform {
	return PLATFORMS.find((platform) => platform === value) ?? 'ios';
}

function networkNamed(value: string): NetworkMode {
	return NETWORK_MODES.find((mode) => mode === value) ?? 'online';
}

const GRADIENT_CHOICE = 'gradient:';

function appThemeNamed(value: string): AppTheme {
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

const MIN_SCALE = 0.55;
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
	const scale = () => {
		const { width, height } = frameSize(props.session.platform);
		const { width: roomWidth, height: roomHeight } = room() ?? { width, height };

		return Math.max(MIN_SCALE, Math.min(MAX_SCALE, roomWidth / width, roomHeight / height));
	};
	const hint = createHint();
	let stage: HTMLElement | undefined;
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
					class='pg-input device-locale'
					aria-label='Phone language'
					value={props.session.locale}
					onChange={(event) => {
						const next = event.currentTarget.value;

						props.session.locale = next;
						void setDiscordLocale(next);
					}}
				>
					<option value={DEFAULT_LOCALE}>{DEFAULT_LOCALE}</option>
					<For each={DISCORD_LOCALES}>
						{(locale) => <option value={locale}>{locale}</option>}
					</For>
				</select>
				<select
					class='pg-input device-zone'
					aria-label='Phone time zone'
					value={phoneZone()}
					onChange={(event) => {
						setPhoneZone(event.currentTarget.value);
						props.session.control.travel(event.currentTarget.value);
					}}
				>
					<For each={DISCORD_ZONES}>{(zone) => <option value={zone}>{zone}</option>}</For>
				</select>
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
				<Show when={props.studio.mode === 'plugin'}>
					<select
						class='pg-input device-network'
						aria-label='Simulated network'
						value={props.session.network}
						onChange={(event) => {
							props.session.network = networkNamed(event.currentTarget.value);
						}}
					>
						<option value='online'>Online</option>
						<option value='slow'>Slow network</option>
						<option value='offline'>Offline</option>
					</select>
					<select
						class='pg-input device-denied'
						aria-label='Deny a permission'
						value={props.session.denied[0] ?? ''}
						onChange={(event) => {
							const permission = event.currentTarget.value;

							props.session.denied = permission ? [permission] : [];
							props.session.reset();
						}}
					>
						<option value=''>All permissions granted</option>
						<For each={props.session.permissionsOf(props.session.source)}>
							{(permission) => <option value={permission}>Deny {permission}</option>}
						</For>
					</select>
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
				<Show when={props.studio.mode === 'plugin'}>
					<Tooltip
						class='pg-icon-button device-restart'
						label={hint('Restart', KEYS.run)}
						side='bottom'
						aria-label='Restart'
						disabled={!props.session.ready}
						onClick={() => props.session.reset()}
					>
						<RestartIcon />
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
			<div class='device-stage' ref={(element) => (stage = element)}>
				<div class='device-fit' style={{ zoom: String(scale()) }}>
					<Phone session={props.session} studio={props.studio} />
				</div>
			</div>
		</section>
	);
}
