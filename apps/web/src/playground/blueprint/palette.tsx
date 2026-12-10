import { For, createMemo, createSignal } from 'solid-js';

import { SearchIcon } from '~/ui/icons';

import { type Category, type PaletteItem, specOf } from './engine';

type PaletteProps = { categories: Category[]; add: (item: PaletteItem) => void };

const FALLBACK_COLOR = '#5865f2';

/**
 * A palette item's node colour, from the spec the engine would give it.
 * @param item The palette item.
 * @returns A CSS colour.
 */
function colorOf(item: PaletteItem): string {
	try {
		return specOf(item.type, item.values, false).color;
	} catch {
		return FALLBACK_COLOR;
	}
}

/**
 * The searchable list of nodes that can be added to the graph, grouped by category.
 * @param props The categories and the callback that adds a node.
 * @returns The palette sidebar.
 */
export function Palette(props: PaletteProps) {
	const [query, setQuery] = createSignal('');
	const colors = createMemo(
		() =>
			new Map(
				props.categories.flatMap((category) =>
					category.items.map((item) => [item, colorOf(item)] as const),
				),
			),
	);
	const shown = createMemo(() => {
		const needle = query().trim().toLowerCase();

		return props.categories
			.map((category) => ({
				...category,
				items: category.items.filter((item) =>
					`${item.label} ${item.description}`.toLowerCase().includes(needle),
				),
			}))
			.filter((category) => category.items.length > 0);
	});

	return (
		<aside class='graph-palette'>
			<label class='graph-search'>
				<SearchIcon />
				<input
					placeholder='Search nodes'
					aria-label='Search nodes'
					value={query()}
					onInput={(event) => setQuery(event.currentTarget.value)}
				/>
			</label>
			<div class='graph-palette-list'>
				<For each={shown()} keyed={(category) => category.name}>
					{(category) => (
						<>
							<div class='graph-category'>{category().name}</div>
							<For each={category().items}>
								{(item) => (
									<button
										class='graph-palette-item'
										type='button'
										title={item.description}
										style={{ '--node': colors().get(item) ?? FALLBACK_COLOR }}
										onClick={() => props.add(item)}
									>
										{item.label}
									</button>
								)}
							</For>
						</>
					)}
				</For>
			</div>
		</aside>
	);
}
