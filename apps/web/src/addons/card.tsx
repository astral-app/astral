import { Link } from '@tanstack/solid-router';
import { For, Show } from 'solid-js';

import { BoxIcon, DownloadIcon, PaletteIcon, SparkleIcon, SpeakerIcon } from '~/ui/icons';

import { byline, hash, tagsOf, tintOf } from './describe';
import { installUrl } from './install-link';
import type { Author, Addon } from './types';

export type AddonGlyphProps = { addon: Addon; size?: 'md' | 'lg' };
export type AvatarProps = { author: Author; size?: 'sm' | 'md' };
export type TagProps = { name: string };
export type AddonCardProps = { addon: Addon; index?: number };
export type AddonChipProps = { addon: Addon };

/**
 * An addon's picture: a plugin's glyph, a theme's colours, a sample from a pack, or a box in a bundle's own colours.
 * @param props The addon and the size to draw at.
 * @returns The glyph.
 */
export function AddonGlyph(props: AddonGlyphProps) {
	const addon = () => props.addon;

	return (
		<span
			class='addon-glyph'
			data-kind={addon().kind}
			data-size={props.size ?? 'md'}
			aria-hidden='true'
		>
			<Show when={addon().kind === 'plugin'}>
				<span
					class='glyph-plugin'
					data-tint={tintOf(addon().id)}
					style={{ '--icon': `url(${addon().icon})` }}
				/>
			</Show>
			<Show when={addon().kind === 'theme'}>
				<span class='glyph-theme'>
					<PaletteIcon />
				</span>
			</Show>
			<Show when={addon().kind === 'bundle'}>
				<span
					class='glyph-theme glyph-bundle'
					style={{
						'--tint': addon().theme?.accent,
						'--from': addon().theme?.gradient?.[0],
						'--to': addon().theme?.gradient?.[1],
					}}
				>
					<BoxIcon />
				</span>
			</Show>
			<Show when={addon().kind === 'icon-pack' && addon().iconPack?.icons[8]}>
				{(icon) => <img class='glyph-img' src={icon().src} alt='' />}
			</Show>
			<Show when={addon().kind === 'emoji-pack' && addon().emojiPack?.samples[2]}>
				{(src) => <img class='glyph-img' src={src()} alt='' loading='lazy' />}
			</Show>
			<Show when={addon().kind === 'font-pack'}>
				<span class='glyph-font'>Aa</span>
			</Show>
			<Show when={addon().kind === 'sound-pack'}>
				<span class='glyph-theme'>
					<SpeakerIcon />
				</span>
			</Show>
			<Show when={addon().kind === 'shader'}>
				<span class='glyph-theme'>
					<SparkleIcon />
				</span>
			</Show>
		</span>
	);
}

/**
 * An author's initial on a hue picked from their id and name.
 * @param props The author and the size to draw at.
 * @returns The avatar.
 */
export function Avatar(props: AvatarProps) {
	return (
		<span
			class='avatar'
			data-size={props.size ?? 'sm'}
			style={{ '--hue': hash(props.author.id + props.author.name) % 360 }}
		>
			{props.author.name.charAt(0).toUpperCase()}
		</span>
	);
}

/**
 * A tag pill, coloured by its area.
 * @param props The tag's name.
 * @returns The pill.
 */
export function Tag(props: TagProps) {
	return (
		<span class='tag' data-tag={props.name}>
			{props.name}
		</span>
	);
}

const PLUGIN_TAGS = 2;

function shownTags(addon: Addon): number {
	return addon.parts?.length ?? PLUGIN_TAGS;
}

/**
 * A grid card; the name links to the addon's page and the whole card is its hit target.
 * @param props The addon and its position, which staggers the reveal.
 * @returns The card.
 */
export function AddonCard(props: AddonCardProps) {
	const addon = () => props.addon;

	return (
		<article class='addon-card' style={{ '--i': props.index ?? 0 }}>
			<div class='addon-card-top'>
				<AddonGlyph addon={addon()} />
				<div class='addon-card-head'>
					<h3>
						<Link to='/addons/$id' params={{ id: addon().id }} class='addon-card-link'>
							{addon().name}
						</Link>
					</h3>
					<p class='addon-byline'>
						<span class='avatar-stack'>
							<For each={addon().authors.slice(0, 3)}>
								{(author) => <Avatar author={author} />}
							</For>
						</span>
						<span>{byline(addon().authors.map((author) => author.name))}</span>
					</p>
				</div>
				<span class='addon-card-version'>v{addon().version}</span>
			</div>
			<p class='addon-card-desc'>{addon().description}</p>
			<div class='addon-card-foot'>
				<div class='tags'>
					<For each={tagsOf(addon()).slice(0, shownTags(addon()))}>
						{(tag) => <Tag name={tag} />}
					</For>
				</div>
				<a
					class='addon-install'
					href={installUrl(addon())}
					aria-label={`Install ${addon().name}`}
					data-variant='ghost'
				>
					<DownloadIcon />
					<span>Install</span>
				</a>
			</div>
		</article>
	);
}

/**
 * A compact row for the featured rail.
 * @param props The addon.
 * @returns The row, linking to the addon's page.
 */
export function AddonChip(props: AddonChipProps) {
	return (
		<Link to='/addons/$id' params={{ id: props.addon.id }} class='addon-chip'>
			<AddonGlyph addon={props.addon} />
			<span class='addon-chip-text'>
				<strong>{props.addon.name}</strong>
				<small>{props.addon.description}</small>
			</span>
		</Link>
	);
}
