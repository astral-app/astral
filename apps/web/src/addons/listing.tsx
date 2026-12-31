// Here, not in the route file: a route file's CSS ships with the root bundle on every page.
import './addons.css';
import './filters.css';

import {
	Menu,
	MenuContent,
	MenuItemIndicator,
	MenuRadioGroup,
	MenuRadioItem,
	MenuTrigger,
} from '@ui-sdk/solid/menu';
import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { Link, useHydrated } from '@tanstack/solid-router';
import type { JSX } from '@solidjs/web';

import {
	BoxIcon,
	CheckIcon,
	FilterIcon,
	GridIcon,
	PaletteIcon,
	PlugIcon,
	SparkleIcon,
	SearchIcon,
	SortIcon,
	XIcon,
} from '~/ui/icons';
import { EmptyState } from '~/site/empty-state';
import { docLink } from '~/site/doc-link';

import { featured, listing, tabPool } from './catalog';
import type { ListingSearch, Sort } from './listing-search';
import { restoreLinkForm } from './astral-link';
import { type ListingTab, tabs } from './tabs';
import { type AddonFilter, filtersFromSearch, searchFromFilters } from './filters';
import { AddonCard, AddonChip } from './card';
import { FilterChips } from './filter-chips';
import { FilterMenu } from './filter-menu';
import { animateRail } from './rail';

type SortChoice = Sort | 'best';

const sorts: { value: SortChoice; label: string }[] = [
	{ value: 'best', label: 'Best match' },
	{ value: 'updated', label: 'Recently updated' },
	{ value: 'created', label: 'Release date' },
	{ value: 'name', label: 'Name' },
];

function chosenSort(choice: SortChoice, searching: boolean): Sort | undefined {
	if (choice === 'best') return undefined;

	return choice === 'updated' && !searching ? undefined : choice;
}

type Creator = { icon: () => JSX.Element; href?: string };

// Each tab's Create button: plugins start from the guide, themes, shaders, packs and bundles in addon studio's builders.
const creators = {
	plugins: { icon: () => <PlugIcon /> },
	themes: { icon: () => <PaletteIcon />, href: '/studio?mode=theme' },
	shaders: { icon: () => <SparkleIcon />, href: '/studio?mode=shader' },
	packs: { icon: () => <GridIcon />, href: '/studio?mode=icon-pack' },
	bundles: { icon: () => <BoxIcon />, href: '/studio?mode=bundle' },
} satisfies Record<ListingTab, Creator>;

const NO_SEARCH: ListingSearch = {};

export type ListingProps = {
	tab: ListingTab;
	search: () => ListingSearch;
	onSearch: (next: ListingSearch) => void;
};

/**
 * One tab of /addons: heading, featured rail, search, sort and filters over a card grid.
 * @param props The tab and its search state.
 * @returns The listing.
 */
export function AddonListing(props: ListingProps) {
	const tab = () => tabs.find((entry) => entry.key === props.tab)!;
	const creator = (): Creator => creators[props.tab];
	const hydrated = useHydrated();
	// The page is written once for every search, so the browser starts from the whole tab and then searches it.
	const search = () => (hydrated() ? props.search() : NO_SEARCH);
	const results = createMemo(() => listing(props.tab, search()));
	const set = (patch: Partial<ListingSearch>) => props.onSearch({ ...props.search(), ...patch });
	const searching = () => Boolean(search().q?.trim());
	const sort = (): SortChoice => search().sort ?? (searching() ? 'best' : 'updated');
	const choices = () => sorts.filter((entry) => entry.value !== 'best' || searching());
	const pool = createMemo(() => tabPool(props.tab));
	const filters = createMemo(() => filtersFromSearch(search()));
	const setFilters = (next: AddonFilter[]) => set(searchFromFilters(next));
	const [menuOpen, setMenuOpen] = createSignal(false);
	let rail: HTMLDivElement | undefined;

	// Only the plugins tab has a featured rail.
	onSettled(() => (rail ? animateRail(rail) : undefined));
	onSettled(restoreLinkForm);

	// As in Unbound and Linear, F opens the filter menu from anywhere outside a text field.
	onSettled(() => {
		function keys(event: KeyboardEvent): void {
			if (event.key !== 'f' || event.metaKey || event.ctrlKey || event.altKey) return;

			if ((event.target as Element | null)?.closest('input, textarea, [contenteditable]'))
				return;

			event.preventDefault();
			setMenuOpen(true);
		}

		window.addEventListener('keydown', keys);

		return () => window.removeEventListener('keydown', keys);
	});

	return (
		<div class='listing'>
			<header class='listing-head reveal' style={{ '--i': 0 }}>
				<h1>{tab().title}</h1>
				<p>{tab().lede}</p>
			</header>

			<Show when={props.tab === 'plugins'}>
				<section class='rail-wrap reveal' style={{ '--i': 1 }} aria-labelledby='featured'>
					<h2 id='featured'>Featured</h2>
					<div
						class='rail'
						ref={(element) => {
							rail = element;
						}}
					>
						<For each={featured}>{(addon) => <AddonChip addon={addon} />}</For>
					</div>
				</section>
			</Show>

			<div class='filter-bar reveal' style={{ '--i': 2 }}>
				<label class='search-field'>
					<SearchIcon />
					<input
						type='search'
						placeholder={`Search ${tab().label.toLowerCase()}…`}
						aria-label={`Search ${tab().label.toLowerCase()}`}
						value={search().q ?? ''}
						onInput={(event) => set({ q: event.currentTarget.value || undefined })}
					/>
					{/* The count sits at the end of the search it answers, instead of on a row of its own. */}
					<span class='listing-count' aria-live='polite'>
						{results().length} {results().length === 1 ? 'result' : 'results'}
					</span>
					<Show when={search().q || filters().length > 0}>
						<button
							type='button'
							class='clear-btn'
							onClick={() => props.onSearch({ sort: search().sort })}
						>
							<XIcon />
							Clear
						</button>
					</Show>
				</label>
				<FilterMenu
					pool={pool()}
					filters={filters()}
					onChange={setFilters}
					open={menuOpen()}
					onOpenChange={setMenuOpen}
					triggerVariant='secondary'
					triggerClass='filter-btn'
					triggerLabel='Filter'
				>
					<FilterIcon />
					<span>Filter</span>
					<kbd>F</kbd>
				</FilterMenu>
				<Menu>
					<MenuTrigger data-variant='secondary' class='sort-btn'>
						<SortIcon />
						<span>{sorts.find((entry) => entry.value === sort())!.label}</span>
					</MenuTrigger>
					<MenuContent side='bottom' align='end' sideOffset={8}>
						<MenuRadioGroup
							value={sort()}
							onValueChange={(value) =>
								set({ sort: chosenSort(value as SortChoice, searching()) })
							}
						>
							<For each={choices()}>
								{(entry) => (
									<MenuRadioItem value={entry.value} closeOnSelect>
										<MenuItemIndicator>
											<CheckIcon />
										</MenuItemIndicator>
										{entry.label}
									</MenuRadioItem>
								)}
							</For>
						</MenuRadioGroup>
					</MenuContent>
				</Menu>
				<Show
					when={creator().href}
					fallback={
						<Link
							{...docLink('developer', 'first-plugin')}
							data-variant='primary'
							class='make-btn'
							// The label hides on phones, so name the button for screen readers.
							aria-label='Create'
						>
							{creator().icon()}
							<span>Create</span>
						</Link>
					}
				>
					{(href) => (
						<a
							href={href()}
							data-variant='primary'
							class='make-btn'
							aria-label='Create'
						>
							{creator().icon()}
							<span>Create</span>
						</a>
					)}
				</Show>
			</div>

			<Show when={filters().length > 0}>
				<FilterChips filters={filters()} pool={pool()} onChange={setFilters} />
			</Show>

			<Show
				when={results().length > 0}
				fallback={
					<EmptyState icon={<SearchIcon />} title='Nothing matches'>
						Try another word, or clear the filters.
					</EmptyState>
				}
			>
				<div class='addon-grid'>
					<For each={results()}>
						{(addon, index) => (
							<AddonCard addon={addon} index={Math.min(index(), 12)} />
						)}
					</For>
				</div>
			</Show>
		</div>
	);
}
