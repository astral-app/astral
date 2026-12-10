// The main card of an addon's page: what a plugin offers and asks for, or a preview of a theme or pack.
import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';

import { ShieldIcon, SlidersIcon } from '~/ui/icons';

import { type Addon, areaNames, areaOf } from './catalog';
import { permissionWords } from './permissions';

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

/** A chat screen painted in the theme's own colours. */
type ThemePreviewProps = { theme: NonNullable<Addon['theme']> };

function ThemePreview(props: ThemePreviewProps) {
	const theme = () => props.theme;
	const bubbles = [
		'Has anyone tried the new theme?',
		"It's so soft on the eyes",
		'Corners look rounder too',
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
				<div class='theme-bar'>
					<span class='theme-hash'>#</span> general
				</div>
				<For each={bubbles}>
					{(text, index) => (
						<div class='theme-msg' style={{ '--i': index() }}>
							<span class='theme-avatar' />
							<span>
								<b>{['mana', 'ember', 'soft'][index()]}</b>
								<p>{text}</p>
							</span>
						</div>
					)}
				</For>
				<div class='theme-input'>
					Message #general <span class='theme-send' />
				</div>
			</div>
			<div class='theme-facts'>
				<h3>Palette</h3>
				<div class='swatches'>
					<For each={theme().swatches}>
						{(color) => (
							<span class='swatch' style={{ background: color }} title={color} />
						)}
					</For>
				</div>
				<Show when={theme().gradient}>
					{(gradient) => (
						<p>
							Background fades from <code>{gradient()[0]}</code> to{' '}
							<code>{gradient()[1]}</code>.
						</p>
					)}
				</Show>
				<Show when={theme().radiusScale}>
					{(scale) => <p>Corners {scale()}× rounder.</p>}
				</Show>
				<Show when={theme().fontScale}>
					{(scale) => <p>Text {Math.round((scale() - 1) * 100)}% larger.</p>}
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

function FontSpecimen(props: FontSpecimenProps) {
	return (
		<div class='pack-preview'>
			<p class='font-sample'>The quick brown fox jumps over the lazy dog</p>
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

/**
 * An addon page's main column: its preview, settings and permissions.
 * @param props The addon.
 * @returns The column.
 */
export function AddonBody(props: AddonProps) {
	const addon = () => props.addon;

	return (
		<div class='addon-body'>
			<Show when={addon().theme}>{(theme) => <ThemePreview theme={theme()} />}</Show>
			<Show when={addon().iconPack}>{(pack) => <IconGrid pack={pack()} />}</Show>
			<Show when={addon().emojiPack}>{(pack) => <EmojiGrid pack={pack()} />}</Show>
			<Show when={addon().fontPack}>{(pack) => <FontSpecimen pack={pack()} />}</Show>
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
