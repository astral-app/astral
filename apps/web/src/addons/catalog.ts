// The addon catalog's data and lookups. Importing this loads every addon's details, so routes import it only in what they split off.
import { addons } from 'virtual:astral-addons';

import { catalogIndex } from './catalog-wasm';
import { tagsOf } from './describe';
import { filtersFromSearch } from './filters';
import type { ListingSearch } from './listing-search';
import { type ListingTab, tabs } from './tabs';

export { addons };

/**
 * Looks up an addon by id.
 * @param id The addon's id.
 * @returns The addon, or undefined when no addon has that id.
 */
export const findAddon = (id: string) => addons.find((addon) => addon.id === id);
export const pluginCount = addons.filter((addon) => addon.kind === 'plugin').length;

/** Plugins the landing page and the listing's rail lead with. */
export const featuredIds = [
	'astral.message-logger',
	'astral.channel-typing-indicators',
	'astral.live-markdown',
	'astral.pronoundb',
	'astral.reviewdb',
	'astral.chat-bubbles',
	'astral.translate',
	'astral.custom-rpc',
];
export const featured = featuredIds.map(findAddon).filter((addon) => addon !== undefined);

/**
 * Every addon a tab holds, before any search or filter.
 * @param tab The tab.
 * @returns The tab's addons.
 */
export const tabPool = (tab: ListingTab) =>
	addons.filter((addon) => tabs.find((entry) => entry.key === tab)!.kinds.includes(addon.kind));

let listIndexes: ReturnType<typeof catalogIndex> | undefined;

/**
 * The tab's addons that match the search and filters, in the chosen order; crates/catalog does the matching.
 * @param tab The tab.
 * @param search The search text, sort and filters.
 * @returns The matching addons, sorted.
 */
export function listing(tab: ListingTab, search: ListingSearch) {
	listIndexes ??= catalogIndex(addons, tagsOf);

	return listIndexes({
		kinds: tabs.find((entry) => entry.key === tab)!.kinds,
		q: search.q,
		sort: search.sort,
		filters: filtersFromSearch(search),
		now: Date.now(),
	}).map((index) => addons[index]!);
}
