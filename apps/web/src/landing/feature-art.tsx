import type { JSX } from '@solidjs/web';
import { For } from 'solid-js';

import {
	AlertIcon,
	CheckIcon,
	DiscordIcon,
	PaletteIcon,
	PlugIcon,
	RefreshIcon,
	ShieldIcon,
	SmileIcon,
} from '~/ui/icons';
import { assets } from '~/site/data';

// Looping illustrations for the landing spotlight, pure markup and CSS. Each restarts when its scene is shown.
// The resting styles are the finished frame, so reduced motion shows a still picture.

type SpeedArtProps = { launch: number };
type Message = { name: string; tone: string; width: number };
type PhoneProps = { os: string; name: string; badge: string };

/**
 * Indexes an element for staggered CSS.
 * @param index Its position.
 * @returns The `--i` custom property.
 */
function n(index: number): JSX.CSSProperties {
	return { '--i': index };
}

const messages: Message[] = [
	{ name: 'nova', tone: 'violet', width: 86 },
	{ name: 'kit', tone: 'pink', width: 62 },
	{ name: 'juno', tone: 'indigo', width: 92 },
	{ name: 'ash', tone: 'orchid', width: 54 },
	{ name: 'remy', tone: 'violet', width: 74 },
	{ name: 'sol', tone: 'indigo', width: 66 },
];
// Frame times as a share of the 8.3 ms budget of a 120 Hz frame: always well under the line.
const frames = [44, 52, 40, 48, 58, 42, 46, 50, 38, 54, 47, 43, 56, 41, 49, 45];

/**
 * One chat message: avatar, name and a line of text.
 * @param props The message.
 * @returns The message.
 */
function ChatLine(props: Message) {
	return (
		<span class='fa-msg' data-tone={props.tone}>
			<span class='fa-avatar' />
			<span class='fa-lines'>
				<b>{props.name}</b>
				<span class='fa-text' style={{ width: `${props.width}%` }} />
			</span>
		</span>
	);
}

/**
 * Discord scrolling a busy chat smoothly, beside a frame graph where astral's share of each frame is a sliver.
 * @param props astral's launch cost in milliseconds.
 * @returns The illustration.
 */
export function SpeedArt(props: SpeedArtProps) {
	return (
		<div class='art-speed'>
			<span class='fa-win fa-chatwin'>
				<span class='fa-win-head'>
					<DiscordIcon />
					<span># general</span>
				</span>
				<span class='fa-scroll'>
					<span class='fa-feed'>
						<For each={[...messages, ...messages]}>
							{(message) => <ChatLine {...message} />}
						</For>
					</span>
				</span>
			</span>
			<span class='fa-launch'>
				<img src={assets.logo} alt='' />
				<span class='fa-launch-text'>
					<b>Launch</b>
					<span class='fa-launch-bar'>
						<i />
					</span>
				</span>
				<small class='fa-launch-ms' style={{ '--launch-ms': props.launch }} />
			</span>
			<span class='fa-hud'>
				<span class='fa-fps'>
					<b>120</b>
					<small>fps</small>
				</span>
				<span class='fa-graph'>
					<span class='fa-budget'>8.3 ms</span>
					<span class='fa-frames'>
						<For each={[...frames, ...frames]}>
							{(height) => (
								<span class='fa-frame' style={{ height: `${height}%` }}>
									<i />
								</span>
							)}
						</For>
					</span>
				</span>
			</span>
		</div>
	);
}

const plugins = ['Add Attachments', 'Always Animate', 'Anonymise Files'];

/**
 * A plugin list where one plugin crashes: astral switches it off and says so, while Discord keeps running.
 * @returns The illustration.
 */
export function SandboxArt() {
	return (
		<div class='art-sandbox'>
			<span class='fa-win'>
				<span class='fa-win-head'>
					<PlugIcon />
					<span>Plugins</span>
				</span>
				<For each={plugins}>
					{(name, index) => (
						<span
							class='fa-plug'
							data-crash={index() === 1 ? '' : undefined}
							style={n(index())}
						>
							<span class='fa-plug-icon'>
								<PlugIcon />
								<AlertIcon />
							</span>
							<span class='fa-plug-text'>
								<b>{name}</b>
								<small>
									<span>Running</span>
									<span>Crashed</span>
									<span>Turned off by astral</span>
								</small>
							</span>
							<span class='fa-toggle' />
						</span>
					)}
				</For>
			</span>
			<span class='fa-toast'>
				<ShieldIcon />
				<span>
					<b>Plugin turned off</b>
					<small>Always Animate crashed. Discord didn't.</small>
				</span>
			</span>
		</div>
	);
}

const tones = ['violet', 'pink', 'indigo', 'orchid'];

/**
 * A small Discord window restyled by a theme picker: a cursor clicks each swatch and colours,
 * corners, server icons and the font all change together.
 * @returns The illustration.
 */
export function ThemeArt() {
	return (
		<div class='art-theme'>
			<span class='fa-app'>
				<span class='fa-rail'>
					<For each={[0, 1, 2, 3]}>
						{(index) => <span class='fa-server' style={n(index)} />}
					</For>
				</span>
				<span class='fa-room'>
					<span class='fa-room-head'>
						<span># lounge</span>
						<span class='fa-font'>Aa</span>
					</span>
					<For each={messages.slice(0, 3)}>
						{(message, index) => (
							<span class='fa-say' style={n(index())}>
								<span class='fa-avatar' />
								<span class='fa-lines'>
									<b>{message.name}</b>
									<span class='fa-text' style={{ width: `${message.width}%` }} />
								</span>
							</span>
						)}
					</For>
					<span class='fa-react'>
						<SmileIcon />3
					</span>
					<span class='fa-composer' />
				</span>
			</span>
			<span class='fa-picker'>
				<PaletteIcon />
				<span class='fa-swatches'>
					<span class='fa-picked' />
					<For each={tones}>{(tone) => <span class='fa-pick' data-tone={tone} />}</For>
				</span>
			</span>
			<svg class='fa-cursor' viewBox='0 0 16 20'>
				<path d='M1 1v15l4-4 3 7 3-1.4-3-6.6h6Z' />
			</svg>
		</div>
	);
}

/**
 * One phone running astral's plugin list, its switches flipping on once the core reaches it.
 * @param props The platform and what it doesn't need.
 * @returns The phone.
 */
function Phone(props: PhoneProps) {
	return (
		<span class='fa-phone' data-os={props.os}>
			<span class='fa-screen'>
				<span class='fa-cam' />
				<For each={[0, 1, 2]}>
					{(index) => (
						<span class='fa-setting' style={n(index)}>
							<span class='fa-bar' />
							<span class='fa-toggle' />
						</span>
					)}
				</For>
			</span>
			<b class='fa-os'>{props.name}</b>
			<span class='fa-badge'>
				<CheckIcon />
				{props.badge}
			</span>
		</span>
	);
}

/**
 * One astral core reaching an iPhone and an Android phone at once, keeping them in sync, neither jailbroken nor rooted.
 * @returns The illustration.
 */
export function CoreArt() {
	return (
		<div class='art-core'>
			<Phone os='ios' name='iPhone' badge='No jailbreak' />
			<span class='fa-wire' data-dir='left' />
			<span class='fa-core'>
				<img src={assets.logo} alt='' />
				<span class='fa-synced'>
					<RefreshIcon />
					Synced
				</span>
			</span>
			<span class='fa-wire' />
			<Phone os='android' name='Android' badge='No root' />
		</div>
	);
}
