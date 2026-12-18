import './status-bar.css';

import { For, Show, createSignal, onCleanup } from 'solid-js';

import type { PhonePlatform } from '../session';

import { phoneNow } from './phone-clock';

const CLOCK_MS = 1000;
const CLOCK = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const WIFI_WAVES = [
	'M0.35 3.62A11.93 11.93 0 0 1 16.65 3.62L15.45 4.82A10.23 10.23 0 0 0 1.55 4.82Z',
	'M3.36 6.62A7.68 7.68 0 0 1 13.64 6.62L12.44 7.83A5.98 5.98 0 0 0 4.56 7.83Z',
	'M6.37 9.64A3.43 3.43 0 0 1 10.63 9.64L8.5 11.76Z',
];
const SIGNAL_BARS = [
	{ x: 0, height: 6.33 },
	{ x: 5.33, height: 8.33 },
	{ x: 10.67, height: 10.67 },
	{ x: 16, height: 13 },
];
const BATTERY_BODY =
	'M19.39 0C21.01 0 21.81 0 22.68 0.27C23.63 0.62 24.38 1.37 24.73 2.32C25 3.19 25 3.99 25 5.61L25 7.39C25 9.01 25 9.81 24.73 10.68C24.38 11.63 23.63 12.38 22.68 12.73C21.81 13 21.01 13 19.39 13L5.61 13C3.99 13 3.19 13 2.32 12.73C1.37 12.38 0.62 11.63 0.27 10.68C0 9.81 0 9.01 0 7.39L0 5.61C0 3.99 0 3.19 0.27 2.32C0.62 1.37 1.37 0.62 2.32 0.27C3.19 0 3.99 0 5.61 0Z';
const BATTERY_CAP =
	'M25.67 4.05v4.95C27.02 8.72 27.67 7.62 27.67 6.53C27.67 5.43 27.02 4.33 25.67 4.05Z';

const ANDROID_WIFI = 'M12 21 24 6.2C21.6 4.3 17.2 2.6 12 2.6S2.4 4.3 0 6.2Z';
const ANDROID_SIGNAL = 'M2 22H22V2Z';
const ANDROID_BATTERY =
	'M15.67 4H14V2h-4v2H8.33C7.6 4 7 4.6 7 5.33v15.33C7 21.4 7.6 22 8.33 22h7.33C16.4 22 17 21.4 17 20.67V5.33C17 4.6 16.4 4 15.67 4Z';

function clockText(): string {
	const parts = CLOCK.formatToParts(new Date(phoneNow()));
	const part = (type: string) => parts.find((entry) => entry.type === type)?.value ?? '';

	return `${part('hour')}:${part('minute')}`;
}

/**
 * The phone's status bar with the current time, as iOS 27 draws it on an iPhone 16 or Android 15 on a Pixel.
 * @param props The simulated platform.
 * @returns The bar.
 */
export function StatusBar(props: { platform: PhonePlatform }) {
	const [second, setSecond] = createSignal(0);
	const timer = setInterval(() => setSecond((count) => count + 1), CLOCK_MS);
	const time = () => {
		second();

		return clockText();
	};

	onCleanup(() => clearInterval(timer));

	return (
		<div class='status-bar'>
			<span class='status-time'>{time()}</span>
			<Show
				when={props.platform === 'android'}
				fallback={
					<span class='status-icons' aria-hidden='true'>
						<svg class='status-signal' viewBox='0 0 19.33 13'>
							{SIGNAL_BARS.map(({ x, height }) => (
								<rect
									x={x}
									y={13 - height}
									width='3.33'
									height={height}
									rx='1.63'
								/>
							))}
						</svg>
						<svg class='status-wifi' viewBox='0 0 17 12.33'>
							{WIFI_WAVES.map((wave) => (
								<path d={wave} />
							))}
						</svg>
						<svg class='status-battery' viewBox='0 0 27.67 13'>
							<path d={BATTERY_BODY} />
							<path d={BATTERY_CAP} />
						</svg>
					</span>
				}
			>
				<span class='status-icons' aria-hidden='true'>
					<For each={[ANDROID_WIFI, ANDROID_SIGNAL, ANDROID_BATTERY]}>
						{(icon) => (
							<svg class='status-android' viewBox='0 0 24 24'>
								<path d={icon} />
							</svg>
						)}
					</For>
				</span>
			</Show>
		</div>
	);
}
