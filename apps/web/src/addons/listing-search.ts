import { type FilterSearch, type RawSearch, readFilters } from './filters';

export type Sort = 'updated' | 'created' | 'name';
export type ListingSearch = { q?: string; sort?: Sort } & FilterSearch;

/**
 * A listing route's search params, with anything malformed dropped.
 * @param search The raw search params.
 * @returns The search the listing understands.
 */
export const readSearch = (search: RawSearch): ListingSearch => ({
	q: typeof search.q === 'string' && search.q ? search.q : undefined,
	sort:
		search.sort === 'name' || search.sort === 'created' || search.sort === 'updated'
			? search.sort
			: undefined,
	...readFilters(search),
});
