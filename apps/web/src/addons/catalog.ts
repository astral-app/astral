// The addon catalog as the site reads it: lookups, listing tabs, tags and formatting.
import { addons } from "virtual:astral-addons";
import { type FilterSearch, applyFilters, filtersFromSearch, readFilters } from "./filters";
import type { Addon, AddonKind } from "./types";

export { addons };
export type { Addon };

export type ListingTab = "plugins" | "themes" | "packs";

export const tabs: {
	key: ListingTab;
	path: `/addons/${ListingTab}`;
	label: string;
	title: string;
	lede: string;
	kinds: AddonKind[];
}[] = [
	{
		key: "plugins",
		path: "/addons/plugins",
		label: "Plugins",
		title: "Plugins",
		lede: "Signed, sandboxed Lua that changes how Discord works.",
		kinds: ["plugin"],
	},
	{
		key: "themes",
		path: "/addons/themes",
		label: "Themes",
		title: "Themes",
		lede: "Recolour Discord, top to bottom.",
		kinds: ["theme"],
	},
	{
		key: "packs",
		path: "/addons/packs",
		label: "Packs",
		title: "Icon, emoji and font packs",
		lede: "New icons, emoji and fonts in one go.",
		kinds: ["icon-pack", "emoji-pack", "font-pack"],
	},
];

export const kindLabel: Record<AddonKind, string> = {
	plugin: "Plugin",
	theme: "Theme",
	"icon-pack": "Icon pack",
	"emoji-pack": "Emoji pack",
	"font-pack": "Font pack",
};

export const tabOf = (kind: AddonKind) => tabs.find((tab) => tab.kinds.includes(kind))!;
export const findAddon = (id: string) => addons.find((addon) => addon.id === id);
export const pluginCount = addons.filter((addon) => addon.kind === "plugin").length;

/** Plugins the landing page and the listing's rail lead with. */
export const featuredIds = [
	"astral.message-logger",
	"astral.channel-typing-indicators",
	"astral.live-markdown",
	"astral.pronoundb",
	"astral.reviewdb",
	"astral.chat-bubbles",
	"astral.translate",
	"astral.custom-rpc",
];
export const featured = featuredIds.map(findAddon).filter((addon) => addon !== undefined);

// What a plugin works with, read from the permissions its manifest declares.
const areas: [string, string[]][] = [
	["Messages", ["discord.messages", "discord.messages.content", "discord.messages.send", "messages.local", "messages.display", "ui.message_actions", "ui.message_background", "events.messages", "events.messages.filter", "ui.text"]],
	["Composer", ["ui.composer", "commands"]],
	["Media", ["media.save", "media.picker", "media.offer", "ui.images", "files.read", "audio"]],
	["People", ["discord.users", "discord.members", "discord.relationships"]],
	["Servers", ["discord.guilds", "discord.permissions"]],
	["Web", ["network", "web.inject", "ui.web_auth"]],
	["Alerts", ["ui.notifications", "background"]],
];
export const areaNames = areas.map(([name]) => name);
/** The area a permission belongs to, which colours it on an addon's page. */
export const areaOf = (permission: string) => areas.find(([, keys]) => keys.includes(permission))?.[0];

export function tagsOf(addon: Addon): string[] {
	if (addon.kind !== "plugin") return [kindLabel[addon.kind]];
	const keys = new Set(addon.permissions.map((permission) => permission.key));
	return areas.filter(([, permissions]) => permissions.some((key) => keys.has(key))).map(([name]) => name);
}

// One slot per planet; addons.css gives each its pastel.
const tints = ["mercury", "venus", "earth", "mars", "jupiter", "saturn", "uranus", "neptune"] as const;
export type Tint = (typeof tints)[number];

/** A stable hue for an id, so a plugin keeps its colour everywhere. */
export function hash(text: string) {
	let value = 0;
	for (const char of text) value = (value * 31 + char.charCodeAt(0)) >>> 0;
	return value;
}
export const tintOf = (id: string): Tint => tints[hash(id) % tints.length];

export const installUrl = (addon: Addon) => `astral://install/${addon.kind}/${addon.id}`;
export const commitUrl = (sha: string) => `https://github.com/astral-app/astral/commit/${sha}`;
export const pullUrl = (pr: number) => `https://github.com/astral-app/astral/pull/${pr}`;
export const profileUrl = (id: string) => (id === "0" ? undefined : `https://discord.com/users/${id}`);

// Fixed locale and zone, so the prerendered page and the browser print the same date.
const dateFormat = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });
export const formatDate = (iso: string) => dateFormat.format(new Date(iso));

export function formatSize(bytes: number) {
	if (bytes < 1024) return `${bytes} B`;
	if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
	return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function byline(names: string[]) {
	return names.length > 3 ? `${names.slice(0, 3).join(", ")} +${names.length - 3}` : names.join(", ");
}

export type Sort = "updated" | "created" | "name";
export type ListingSearch = { q?: string; sort?: Sort } & FilterSearch;

export const readSearch = (search: Record<string, unknown>): ListingSearch => ({
	q: typeof search.q === "string" && search.q ? search.q : undefined,
	sort: search.sort === "name" || search.sort === "created" ? search.sort : undefined,
	...readFilters(search),
});

/** Every addon a tab holds, before any search or filter. */
export const tabPool = (tab: ListingTab) => addons.filter((addon) => tabs.find((entry) => entry.key === tab)!.kinds.includes(addon.kind));

const byDate = (key: "updated" | "created") => (a: Addon, b: Addon) => (b[key] ?? "").localeCompare(a[key] ?? "") || a.name.localeCompare(b.name);

/** The tab's addons that match the search and filters, in the chosen order. */
export function listing(tab: ListingTab, search: ListingSearch) {
	const needle = search.q?.trim().toLowerCase();
	const found = applyFilters(tabPool(tab), filtersFromSearch(search)).filter(
		(addon) => !needle || `${addon.name} ${addon.description} ${addon.authors.map((author) => author.name).join(" ")}`.toLowerCase().includes(needle),
	);
	return found.sort(search.sort === "name" ? (a, b) => a.name.localeCompare(b.name) : byDate(search.sort ?? "updated"));
}
