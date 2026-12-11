import { For, Show, createSignal, onSettled } from 'solid-js';

import {
	EMOJI_CATEGORIES,
	loadEmoji,
	searchEmoji,
	type EmojiEntry,
} from '~/playground/discord-data/emoji';

export type EmojiPickerProps = { pick: (emoji: EmojiEntry) => void };

/**
 * Discord's emoji picker: a search field, category tabs and the grid, from Phoenix's emoji data.
 * @param props What to do with the picked emoji.
 * @returns The picker.
 */
export function EmojiPicker(props: EmojiPickerProps) {
	const [entries, setEntries] = createSignal<EmojiEntry[]>([]);
	const [query, setQuery] = createSignal('');
	const [category, setCategory] = createSignal<string>('people');

	function shown() {
		const all = entries();

		return query()
			? searchEmoji(all, query())
			: all.filter((entry) => entry.category === category());
	}

	onSettled(() => {
		void loadEmoji().then(setEntries);
	});

	return (
		<div class='emoji-picker'>
			<input
				class='emoji-search'
				placeholder='Find the perfect emoji'
				value={query()}
				onInput={(event) => setQuery(event.currentTarget.value)}
			/>
			<Show when={!query()}>
				<div class='emoji-tabs'>
					<For each={EMOJI_CATEGORIES}>
						{(name) => (
							<button
								type='button'
								class={['emoji-tab', { active: category() === name }]}
								onClick={() => setCategory(name)}
							>
								{name}
							</button>
						)}
					</For>
				</div>
			</Show>
			<div class='emoji-grid'>
				<For each={shown()}>
					{(entry) => (
						<button
							type='button'
							class='emoji-cell'
							title={`:${entry.names[0]}:`}
							onClick={() => props.pick(entry)}
						>
							{entry.surrogates}
						</button>
					)}
				</For>
			</div>
		</div>
	);
}
