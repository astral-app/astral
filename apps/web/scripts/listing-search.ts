import { tabs } from '../src/addons/tabs';

/**
 * Whether an address opens an addon listing with a search, whose results the prerendered page does not show.
 * @param url The requested address.
 * @returns Whether to render the page for this request.
 */
export function isListingSearch(url: string): boolean {
	const { pathname, search } = new URL(url);
	const page = pathname.replace(/\/$/, '');

	return search !== '' && tabs.some((tab) => tab.path === page);
}
