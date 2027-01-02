// The main card of an addon's page: what a plugin offers and asks for, or a preview of a theme or pack.
import type { JSX } from '@solidjs/web';
import { ClientOnly } from '@tanstack/solid-router';
import { createSignal, For, lazy, Loading, onCleanup, Show } from 'solid-js';

import { Button } from '~/ui';
import {
	ChevronLeftIcon,
	FontIcon,
	GridIcon,
	PaletteIcon,
	ShieldIcon,
	SlidersIcon,
	SmileIcon,
	SparkleIcon,
	SpeakerIcon,
} from '~/ui/icons';

import { areaNames, areaOf } from './describe';
import type { Addon, PackSound } from './types';
import { soundLabel } from './discord-sounds';
import { permissionWords } from './permissions';
import { Screens } from './screens';

const ShaderView = lazy(() =>
	import('~/studio/sim/shader-view').then((module) => ({ default: module.ShaderView })),
);

const CLOCK_NUMBERS = 4;
const COLOR_NUMBERS = 4;
const COLOR_COUNT = 1;

function rank(key: string) {
	const index = areaNames.indexOf(areaOf(key) ?? '');

	return index < 0 ? areaNames.length : index;
}
const byArea = (permissions: Addon['permissions']) =>
	[...permissions].sort((a, b) => rank(a.key) - rank(b.key));

type SectionProps = {
	id: string;
	title: string;
	icon: () => JSX.Element;
	children: JSX.Element;
	note?: string;
};
type AddonProps = { addon: Addon };

function Section(props: SectionProps) {
	return (
		<section class='addon-section' aria-labelledby={props.id}>
			<h2 id={props.id}>
				{props.icon()}
				{props.title}
			</h2>
			<Show when={props.note}>
				<p class='addon-section-note'>{props.note}</p>
			</Show>
			{props.children}
		</section>
	);
}

/** The plugin's settings page as astral draws it, from its settings.toml. */
function Settings(props: AddonProps) {
	return (
		<Section id='settings' title='Settings' icon={() => <SlidersIcon />}>
			<div class='mock-settings'>
				<For each={props.addon.settings}>
					{(setting) => (
						<div class='mock-row'>
							<span>
								<strong>{setting.title}</strong>
								<Show when={setting.subtitle}>
									<small>{setting.subtitle}</small>
								</Show>
							</span>
							<span
								class='mock-control'
								data-type={setting.type}
								aria-hidden='true'
							/>
						</div>
					)}
				</For>
			</div>
		</Section>
	);
}

function Permissions(props: AddonProps) {
	return (
		<Section id='permissions' title='What it can access' icon={() => <ShieldIcon />}>
			<ul class='perm-list'>
				{/* Grouped by area, so rows of one colour sit together. */}
				<For each={byArea(props.addon.permissions)}>
					{(permission) => {
						const [Icon, text] = permissionWords(permission.key, permission.text);

						return (
							<li title={`${permission.text} (${permission.key})`}>
								<span class='perm-icon' data-tag={areaOf(permission.key)}>
									<Icon />
								</span>
								{text}
							</li>
						);
					}}
				</For>
			</ul>
		</Section>
	);
}

/** A phone open on a Discord chat, painted in the theme's own colours. */
type ThemePreviewProps = { theme: NonNullable<Addon['theme']> };

function ThemePreview(props: ThemePreviewProps) {
	const theme = () => props.theme;
	const messages = [
		{ name: 'mana', time: '9:38', text: 'Has anyone tried the new theme?' },
		{ name: 'ember', time: '9:40', text: "It's so soft on the eyes" },
		{ name: 'soft', time: '9:41', text: 'Corners look rounder too' },
	];

	return (
		<div class='theme-stage'>
			<div
				class='theme-phone'
				style={{
					'--from': theme().gradient?.[0] ?? '#1E1F22',
					'--to': theme().gradient?.[1] ?? '#111214',
					'--accent': theme().accent,
					'--ink': theme().swatches[1] ?? '#F2F3F5',
					'--radius': theme().radiusScale ?? 1,
				}}
			>
				<div class='theme-screen'>
					<span class='theme-island' />
					<div class='theme-status'>
						<span>9:41</span>
						<span class='theme-signal'>
							<i />
							<i />
							<i />
							<i />
							<span class='theme-battery' />
						</span>
					</div>
					<div class='theme-bar'>
						<ChevronLeftIcon />
						<span class='theme-hash'>#</span>
						<span>general</span>
					</div>
					<div class='theme-chat'>
						<div class='theme-welcome'>
							<span class='theme-welcome-icon'>#</span>
							<b>Welcome to #general!</b>
							<p>This is the start of the #general channel.</p>
						</div>
						<For each={messages}>
							{(message, index) => (
								<div class='theme-msg' style={{ '--i': index() }}>
									<span class='theme-avatar'>
										{message.name.charAt(0).toUpperCase()}
									</span>
									<span>
										<b>
											{message.name} <small>Today at {message.time}</small>
										</b>
										<p>{message.text}</p>
									</span>
								</div>
							)}
						</For>
					</div>
					<div class='theme-composer'>
						<span class='theme-plus'>+</span>
						<span class='theme-input'>
							Message #general
							<SmileIcon />
						</span>
					</div>
					<span class='theme-home' />
				</div>
			</div>
			<div class='theme-facts'>
				<h2>Palette</h2>
				<div class='swatches'>
					<For each={theme().swatches}>
						{(color) => (
							<span class='swatch' style={{ background: color }} title={color} />
						)}
					</For>
				</div>
				<Show when={theme().gradient || theme().radiusScale || theme().fontScale}>
					<h2>Style</h2>
					{/* A table of traits: a swatch-like tile (the gradient, a scaled corner, scaled text), its name and its value. */}
					<div class='traits'>
						<Show when={theme().gradient}>
							{(gradient) => (
								<figure class='trait'>
									<span
										class='trait-tile trait-gradient'
										style={{
											background: `linear-gradient(170deg, ${gradient()[0]}, ${gradient()[1]})`,
										}}
									/>
									<figcaption>
										<span>Background</span>
										<code>
											{gradient()[0]} → {gradient()[1]}
										</code>
									</figcaption>
								</figure>
							)}
						</Show>
						<Show when={theme().radiusScale}>
							{(scale) => (
								<figure class='trait'>
									<span class='trait-tile'>
										<span class='trait-corner' style={{ '--scale': scale() }} />
									</span>
									<figcaption>
										<span>Corners</span>
										<code>×{scale()}</code>
									</figcaption>
								</figure>
							)}
						</Show>
						<Show when={theme().fontScale}>
							{(scale) => (
								<figure class='trait'>
									<span
										class='trait-tile trait-text'
										style={{ '--scale': scale() }}
									>
										Aa
									</span>
									<figcaption>
										<span>Text size</span>
										<code>×{scale()}</code>
									</figcaption>
								</figure>
							)}
						</Show>
					</div>
				</Show>
			</div>
		</div>
	);
}

type IconGridProps = { pack: NonNullable<Addon['iconPack']> };

function IconGrid(props: IconGridProps) {
	return (
		<div class='pack-preview'>
			<div class='icon-grid'>
				<For each={props.pack.icons}>
					{(icon, index) => (
						<span
							class='icon-cell'
							title={icon.name}
							style={{ '--i': Math.min(index(), 30) }}
						>
							<img src={icon.src} alt={icon.name} loading='lazy' />
						</span>
					)}
				</For>
			</div>
			<p class='pack-note'>
				{props.pack.icons.length} of {props.pack.count} icons. Anything the pack doesn't
				draw keeps Discord's own icon.
			</p>
		</div>
	);
}

type EmojiGridProps = { pack: NonNullable<Addon['emojiPack']> };

function EmojiGrid(props: EmojiGridProps) {
	return (
		<div class='pack-preview'>
			<div class='emoji-grid'>
				<For each={props.pack.samples}>
					{(src) => <img src={src} alt='' loading='lazy' />}
				</For>
			</div>
			<p class='pack-note'>
				{props.pack.count.toLocaleString('en-US')} emoji,{' '}
				{props.pack.animatedCount.toLocaleString('en-US')} of them animated.
			</p>
		</div>
	);
}

type FontSpecimenProps = { pack: NonNullable<Addon['fontPack']> };

const SPECIMEN = 'astral-font-specimen';

function FontSpecimen(props: FontSpecimenProps) {
	const sample = () => props.pack.sample;
	const source = () => (sample()?.src ? `url("${sample()!.src}")` : `local("${sample()?.name}")`);

	return (
		<div class='pack-preview'>
			<style>{`@font-face { font-family: '${SPECIMEN}'; src: ${source()}; font-display: swap; }`}</style>
			<p class='font-sample' style={{ 'font-family': `'${SPECIMEN}', var(--font-body)` }}>
				The quick brown fox jumps over the lazy dog
			</p>
			<table class='font-faces'>
				<tbody>
					<For each={props.pack.faces}>
						{([weight, face]) => (
							<tr>
								<th>{weight}</th>
								<td>{face}</td>
							</tr>
						)}
					</For>
				</tbody>
			</table>
		</div>
	);
}

type SoundListProps = { pack: NonNullable<Addon['soundPack']> };

function SoundList(props: SoundListProps) {
	const [playing, setPlaying] = createSignal('');
	let player: HTMLAudioElement | undefined;
	let waiting: PackSound[] = [];

	onCleanup(() => stop());

	function stop() {
		waiting = [];
		player?.pause();
		setPlaying('');
	}

	function play(sound: PackSound) {
		player?.pause();
		player = new Audio(sound.src);
		player.addEventListener('ended', next);
		setPlaying(sound.name);
		void player.play().catch(stop);
	}

	function next() {
		const [sound, ...rest] = waiting;
		waiting = rest;

		if (sound) {
			play(sound);
		} else {
			setPlaying('');
		}
	}

	function playOne(sound: PackSound) {
		waiting = [];
		play(sound);
	}

	function playAll() {
		if (playing()) {
			stop();
			return;
		}

		waiting = [...props.pack.sounds];
		next();
	}

	return (
		<div class='pack-preview'>
			<Button variant='secondary' size='sm' class='sound-all' onClick={playAll}>
				<SpeakerIcon />
				{playing() ? 'Stop' : 'Play all'}
			</Button>
			<div class='sound-list'>
				<For each={props.pack.sounds}>
					{(sound) => (
						<button
							type='button'
							class={playing() === sound.name ? 'sound-tile playing' : 'sound-tile'}
							style={{ '--sound-length': `${sound.lengthMs ?? 1000}ms` }}
							onClick={() => playOne(sound)}
						>
							<span>{sound.moment ?? soundLabel(sound.name)}</span>
							<span class='sound-wave' aria-hidden='true'>
								<For each={sound.levels}>
									{(level) => <i style={{ height: `${level}%` }} />}
								</For>
							</span>
						</button>
					)}
				</For>
			</div>
			<p class='pack-note'>
				{props.pack.sounds.length} sounds. Anything the pack leaves out keeps Discord's own
				sound.
			</p>
		</div>
	);
}

type ShaderSampleProps = { shader: NonNullable<Addon['shader']> };

/** A shader running in the browser, or its colours where the browser has no WebGPU. */
function ShaderSample(props: ShaderSampleProps) {
	const color = (index: number) => {
		const start = CLOCK_NUMBERS + index * COLOR_NUMBERS;
		const [red, green, blue] = props.shader.inputs
			.slice(start, start + COLOR_NUMBERS)
			.map((part) => Math.round(part * 255));

		return `rgb(${red} ${green} ${blue})`;
	};

	return (
		<div
			class='shader-sample'
			style={{
				'--from': color(0),
				'--to': color(props.shader.inputs[COLOR_COUNT] > 1 ? 1 : 0),
			}}
		>
			<ClientOnly>
				<Loading>
					<ShaderView
						node={{
							kind: 'phoenix-runtime-shader',
							props: {
								shaderSource: props.shader.source,
								uniforms: props.shader.inputs,
							},
							children: [],
						}}
						backdrop='#111214'
						opacity={props.shader.opacity}
					/>
				</Loading>
			</ClientOnly>
		</div>
	);
}

type PartProps = AddonProps & {
	id: string;
	title: string;
	icon: () => JSX.Element;
	children: JSX.Element;
};

/** A preview under its own heading in a bundle, which shows several, and alone for any other addon. */
function Part(props: PartProps) {
	return (
		<Show when={props.addon.kind === 'bundle'} fallback={props.children}>
			<Section id={props.id} title={props.title} icon={props.icon}>
				{props.children}
			</Section>
		</Show>
	);
}

/**
 * An addon page's main column: its preview, settings and permissions.
 * @param props The addon.
 * @returns The column.
 */
export function AddonBody(props: AddonProps) {
	const addon = () => props.addon;

	return (
		<div class='addon-body'>
			<ClientOnly>
				<Screens addon={addon()} />
			</ClientOnly>
			<Show when={addon().theme}>
				{(theme) => (
					<Part addon={addon()} id='theme' title='Theme' icon={() => <PaletteIcon />}>
						<ThemePreview theme={theme()} />
					</Part>
				)}
			</Show>
			<Show when={addon().iconPack}>
				{(pack) => (
					<Part addon={addon()} id='icons' title='Icons' icon={() => <GridIcon />}>
						<IconGrid pack={pack()} />
					</Part>
				)}
			</Show>
			<Show when={addon().emojiPack}>
				{(pack) => (
					<Part addon={addon()} id='emoji' title='Emoji' icon={() => <SmileIcon />}>
						<EmojiGrid pack={pack()} />
					</Part>
				)}
			</Show>
			<Show when={addon().fontPack}>
				{(pack) => (
					<Part addon={addon()} id='font' title='Font' icon={() => <FontIcon />}>
						<FontSpecimen pack={pack()} />
					</Part>
				)}
			</Show>
			<Show when={addon().soundPack}>
				{(pack) => (
					<Part addon={addon()} id='sounds' title='Sounds' icon={() => <SpeakerIcon />}>
						<SoundList pack={pack()} />
					</Part>
				)}
			</Show>
			<Show when={addon().shader}>
				{(shader) => (
					<Part addon={addon()} id='shader' title='Shader' icon={() => <SparkleIcon />}>
						<ShaderSample shader={shader()} />
					</Part>
				)}
			</Show>
			<Show when={addon().settings.length > 0}>
				<Settings addon={addon()} />
			</Show>
			<Show when={addon().permissions.length > 0}>
				<Permissions addon={addon()} />
			</Show>
			<Show when={addon().kind === 'plugin' && addon().permissions.length === 0}>
				<Section id='permissions' title='What it can access' icon={() => <ShieldIcon />}>
					<p class='addon-section-note'>No permissions needed.</p>
				</Section>
			</Show>
		</div>
	);
}
