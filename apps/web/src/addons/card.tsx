import { Link } from "@tanstack/solid-router";
import { For, Show } from "solid-js";
import { DownloadIcon, PaletteIcon } from "~/ui/icons";
import { type Addon, byline, hash, installUrl, tagsOf, tintOf } from "./catalog";
import type { Author } from "./types";

/** An addon's picture: a plugin's glyph, a theme's colours, or a sample from a pack. */
export function AddonGlyph(props: { addon: Addon; size?: "md" | "lg" }) {
	const addon = () => props.addon;
	return (
		<span class="addon-glyph" data-kind={addon().kind} data-size={props.size ?? "md"} aria-hidden="true">
			<Show when={addon().kind === "plugin"}>
				<span class="glyph-plugin" data-tint={tintOf(addon().id)} style={{ "--icon": `url(${addon().icon})` }} />
			</Show>
			<Show when={addon().kind === "theme"}>
				<span class="glyph-theme">
					<PaletteIcon />
				</span>
			</Show>
			<Show when={addon().iconPack?.icons[8]}>{(icon) => <img class="glyph-img" src={icon().src} alt="" />}</Show>
			<Show when={addon().emojiPack?.samples[2]}>{(src) => <img class="glyph-img" src={src()} alt="" loading="lazy" />}</Show>
			<Show when={addon().kind === "font-pack"}>
				<span class="glyph-font">Aa</span>
			</Show>
		</span>
	);
}

export function Avatar(props: { author: Author; size?: "sm" | "md" }) {
	return (
		<span class="avatar" data-size={props.size ?? "sm"} style={{ "--hue": hash(props.author.id + props.author.name) % 360 }}>
			{props.author.name.charAt(0).toUpperCase()}
		</span>
	);
}

export function Tag(props: { name: string }) {
	return (
		<span class="tag" data-tag={props.name}>
			{props.name}
		</span>
	);
}

/** A grid card; the name links to the addon's page and the whole card is its hit target. */
export function AddonCard(props: { addon: Addon; index?: number }) {
	const addon = () => props.addon;
	return (
		<article class="addon-card" style={{ "--i": props.index ?? 0 }}>
			<div class="addon-card-top">
				<AddonGlyph addon={addon()} />
				<div class="addon-card-head">
					<h3>
						<Link to="/addons/$id" params={{ id: addon().id }} class="addon-card-link">
							{addon().name}
						</Link>
					</h3>
					<p class="addon-byline">
						<span class="avatar-stack">
							<For each={addon().authors.slice(0, 3)}>{(author) => <Avatar author={author} />}</For>
						</span>
						<span>{byline(addon().authors.map((author) => author.name))}</span>
					</p>
				</div>
				<span class="addon-card-version">v{addon().version}</span>
			</div>
			<p class="addon-card-desc">{addon().description}</p>
			<div class="addon-card-foot">
				<div class="tags">
					<For each={tagsOf(addon()).slice(0, 2)}>{(tag) => <Tag name={tag} />}</For>
				</div>
				<a class="addon-install" href={installUrl(addon())} aria-label={`Install ${addon().name}`} data-variant="ghost">
					<DownloadIcon />
					Install
				</a>
			</div>
		</article>
	);
}

/** A compact row for the featured rail. */
export function AddonChip(props: { addon: Addon }) {
	return (
		<Link to="/addons/$id" params={{ id: props.addon.id }} class="addon-chip">
			<AddonGlyph addon={props.addon} />
			<span class="addon-chip-text">
				<strong>{props.addon.name}</strong>
				<small>{props.addon.description}</small>
			</span>
		</Link>
	);
}
