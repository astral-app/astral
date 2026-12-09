import { Link } from "@tanstack/solid-router";
import type { JSX } from "@solidjs/web";
import { For, Match, Switch } from "solid-js";
import { AddonGlyph } from "~/addons/card";
import { type Addon, featured, findAddon, pluginCount, tabPool } from "~/addons/catalog";
import { ArrowRightIcon, BellIcon, ChatIcon, UsersIcon } from "~/ui/icons";
import "~/addons/addons.css";
import "./shelf.css";

export const shelfVariants = [
	{ key: "tiles", label: "Tiles" },
	{ key: "drift", label: "Drift" },
	{ key: "groups", label: "By need" },
] as const;
export type ShelfVariant = (typeof shelfVariants)[number]["key"];

const pick = (ids: string[]) => ids.map((id) => findAddon(`astral.${id}`)).filter((addon) => addon !== undefined);

// Plain-language reasons to want a plugin, each with three that answer it.
const groups: { icon: () => JSX.Element; title: string; body: string; addons: Addon[] }[] = [
	{ icon: () => <ChatIcon />, title: "Chat better", body: "Write, fix and read messages your way.", addons: pick(["live-markdown", "translate", "undo-send"]) },
	{ icon: () => <UsersIcon />, title: "Know who's who", body: "See more about the people you talk to.", addons: pick(["pronoundb", "reviewdb", "platform-indicators"]) },
	{ icon: () => <BellIcon />, title: "Miss nothing", body: "Catch what gets deleted or changed.", addons: pick(["message-logger", "relationship-notifier", "channel-typing-indicators"]) },
];

const BrowseAll = (props: { variant: string }) => (
	<Link to="/addons/plugins" data-variant={props.variant}>
		<span>Browse all {pluginCount} plugins</span>
		<ArrowRightIcon />
	</Link>
);

/** A plugin as a small link: its tile, its name and what it does. */
const Tile = (props: { addon: Addon; index: number }) => (
	<Link to="/addons/$id" params={{ id: props.addon.id }} class="shelf-tile reveal" style={{ "--i": props.index }}>
		<AddonGlyph addon={props.addon} />
		<strong>{props.addon.name}</strong>
		<small>{props.addon.description}</small>
	</Link>
);

// Eight favourites in an even grid, the heading and the way to the rest on one line above.
function Tiles() {
	return (
		<>
			<div class="shelf-bar">
				<div class="section-head">
					<p class="eyebrow">Plugins</p>
					<h2>Plugins people keep on</h2>
					<p>A few favourites out of {pluginCount}. Add them here or right inside Discord.</p>
				</div>
				<BrowseAll variant="secondary" />
			</div>
			<div class="shelf-tiles">
				<For each={featured.slice(0, 8)}>{(addon, i) => <Tile addon={addon} index={i()} />}</For>
			</div>
		</>
	);
}

// Every plugin, in three slow rows that drift past in turns, so the count reads as something you can see.
function Drift() {
	const plugins = tabPool("plugins");
	const third = Math.ceil(plugins.length / 3);
	const rows = [0, 1, 2].map((row) => plugins.slice(row * third, (row + 1) * third));
	return (
		<>
			<div class="wrap section-head">
				<p class="eyebrow">Plugins</p>
				<h2>{pluginCount} plugins and counting</h2>
				<p>Turn on the ones you like, right inside Discord. Turn them off just as easily.</p>
			</div>
			<div class="drift">
				<For each={rows}>
					{(row) => (
						<div class="drift-row">
							{/* The second copy makes the loop seamless; it is only there to be seen. */}
							<For each={[false, true]}>
								{(copy) => (
									<div class="drift-run" aria-hidden={copy ? "true" : undefined}>
										<For each={row}>
											{(addon) => (
												<Link to="/addons/$id" params={{ id: addon.id }} class="drift-chip" tabindex={copy ? -1 : undefined}>
													<AddonGlyph addon={addon} />
													{addon.name}
												</Link>
											)}
										</For>
									</div>
								)}
							</For>
						</div>
					)}
				</For>
			</div>
			<div class="shelf-more">
				<BrowseAll variant="primary" />
			</div>
		</>
	);
}

// Three things people want from Discord, each answered by three plugins.
function Groups() {
	return (
		<>
			<div class="section-head">
				<p class="eyebrow">Plugins</p>
				<h2>Find a plugin for that</h2>
				<p>A few favourites out of {pluginCount}, sorted by what they help with.</p>
			</div>
			<div class="need-grid">
				<For each={groups}>
					{(group, i) => (
						<section class="need reveal" style={{ "--i": i() }}>
							<div class="need-head">
								<span class="need-icon">{group.icon()}</span>
								<h3>{group.title}</h3>
								<p>{group.body}</p>
							</div>
							<div class="need-list">
								<For each={group.addons}>
									{(addon) => (
										<Link to="/addons/$id" params={{ id: addon.id }} class="need-row">
											<AddonGlyph addon={addon} />
											<span>
												<strong>{addon.name}</strong>
												<small>{addon.description}</small>
											</span>
										</Link>
									)}
								</For>
							</div>
						</section>
					)}
				</For>
			</div>
			<div class="shelf-more">
				<BrowseAll variant="ghost" />
			</div>
		</>
	);
}

export function PluginShelf(props: { variant: ShelfVariant }) {
	return (
		<section class="shelf" data-look={props.variant}>
			<Switch>
				<Match when={props.variant === "tiles"}>
					<div class="wrap">
						<Tiles />
					</div>
				</Match>
				<Match when={props.variant === "drift"}>
					<Drift />
				</Match>
				<Match when={props.variant === "groups"}>
					<div class="wrap">
						<Groups />
					</div>
				</Match>
			</Switch>
		</section>
	);
}
