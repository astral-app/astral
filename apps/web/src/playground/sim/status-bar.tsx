import './status-bar.css';

import { createSignal, onCleanup } from 'solid-js';

const CLOCK_MS = 1000;
const CLOCK = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const WIFI_OUTER =
	'M8.5713 2.46628C11.0584 2.46639 13.4504 3.38847 15.2529 5.04195C15.3887 5.1696 15.6056 5.16799 15.7393 5.03834L17.0368 3.77487C17.1045 3.70911 17.1422 3.62004 17.1417 3.52735C17.1411 3.43467 17.1023 3.34603 17.0338 3.28104C12.3028 -1.09368 4.83907 -1.09368 0.108056 3.28104C0.0395 3.34598 0 3.4346 0 3.52728C0 3.61996 0.0370 3.70906 0.1047 3.77487L1.40255 5.03834C1.53615 5.16819 1.75327 5.1698 1.88893 5.04195C3.69167 3.38836 6.08395 2.46628 8.5713 2.46628Z';
const WIFI_MIDDLE =
	'M8.56795 6.68656C9.92527 6.68647 11.2341 7.19821 12.2403 8.12234C12.3763 8.25347 12.5907 8.25062 12.7234 8.11594L14.0106 6.79662C14.0784 6.72744 14.116 6.6336 14.115 6.53609C14.114 6.43858 14.0746 6.34556 14.0054 6.27783C10.9416 3.38933 6.19688 3.38933 3.13305 6.27783C3.06384 6.34556 3.02435 6.43862 3.02345 6.53616C3.02254 6.6337 3.06028 6.72751 3.12822 6.79662L4.41513 8.11594C4.54778 8.25062 4.76215 8.25347 4.89823 8.12234C5.90368 7.19882 7.21152 6.68713 8.56795 6.68656Z';
const WIFI_INNER =
	'M11.0924 9.48011C11.0943 9.58546 11.0572 9.68703 10.9899 9.76084L8.81327 12.2156C8.74946 12.2877 8.66247 12.3283 8.5717 12.3283C8.48093 12.3283 8.39394 12.2877 8.33013 12.2156L6.15314 9.76084C6.08585 9.68697 6.04886 9.58537 6.05085 9.48002C6.05284 9.37467 6.09365 9.27491 6.16364 9.20429C7.55374 7.8904 9.5894 7.8904 10.9795 9.20429C11.0494 9.27497 11.0901 9.37476 11.0924 9.48011Z';
const SIGNAL_BARS = [
	{ x: 0, height: 4.69 },
	{ x: 5.3, height: 7.13 },
	{ x: 10.7, height: 9.78 },
	{ x: 16, height: 12.23 },
];

function clockText(): string {
	const parts = CLOCK.formatToParts(new Date());
	const part = (type: string) => parts.find((entry) => entry.type === type)?.value ?? '';

	return `${part('hour')}:${part('minute')}`;
}

/**
 * The phone's status bar with the current time, sized and placed as an iPhone 16 draws it.
 * @returns The bar.
 */
export function StatusBar() {
	const [time, setTime] = createSignal(clockText());
	const timer = setInterval(() => setTime(clockText()), CLOCK_MS);

	onCleanup(() => clearInterval(timer));

	return (
		<div class='status-bar'>
			<span class='status-time'>{time()}</span>
			<span class='status-icons' aria-hidden='true'>
				<svg class='status-signal' viewBox='0 0 19.2 12.23'>
					{SIGNAL_BARS.map(({ x, height }) => (
						<rect x={x} y={12.23 - height} width='3.2' height={height} rx='1.07' />
					))}
				</svg>
				<svg class='status-wifi' viewBox='0 0 17.14 12.33'>
					<path d={WIFI_OUTER} />
					<path d={WIFI_MIDDLE} />
					<path d={WIFI_INNER} />
				</svg>
				<svg class='status-battery' viewBox='0 0 27.33 13'>
					<rect
						class='status-battery-shell'
						x='0.5'
						y='0.5'
						width='24'
						height='12'
						rx='3.8'
					/>
					<path
						class='status-battery-cap'
						d='M26 4.78v4.08a2.2 2.2 0 0 0 1.33-2.04A2.2 2.2 0 0 0 26 4.78Z'
					/>
					<rect x='2' y='2' width='21' height='9' rx='2.5' />
				</svg>
			</span>
		</div>
	);
}
