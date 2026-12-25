import './builders.css';

import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import { loadEmoji, searchEmoji, type EmojiEntry } from '~/studio/discord-data/emoji';
import { Button } from '~/ui';

import { chosenFiles, droppedFiles, type DroppedFile } from './dropped-files';
import { codepointsOf, emojiMatcher } from './emoji-names';
import { SAMPLE_EMOJI, type EmojiPack } from './emoji-pack';
import { emojiSetIn, setSummary, type EmojiSet } from './emoji-set';
import { pickFiles, pickFolder } from './icon-pack';
import { Details, Field, RemoveButton, Section } from './parts';
import { edit } from './editable';

export type EmojiPackBuilderProps = { pack: EmojiPack };

const IMAGES = 'image/png,image/webp,image/gif,image/jpeg,image/svg+xml';
const SETS = `${IMAGES},.zip`;
const SEARCH_LIMIT = 96;
const SHOWN_EMOJI = 240;
const LISTS = ['emoji', 'animated'] as const;

/**
 * The emoji pack form: details, a drop zone for whole sets, and a grid of the emoji.
 * @param props The emoji pack, a store made by `editable`.
 * @returns The builder.
 */
export function EmojiPackBuilder(props: EmojiPackBuilderProps) {
	const [over, setOver] = createSignal(false);
	const [query, setQuery] = createSignal('');
	const [line, setLine] = createSignal('');
	const [discordEmoji, setDiscordEmoji] = createSignal<EmojiEntry[]>([]);
	const names = createMemo(
		() =>
			new Map(
				discordEmoji().map((entry) => [codepointsOf(entry.surrogates), entry.names[0]]),
			),
	);

	const shown = createMemo(() => {
		if (query().trim()) {
			return searchEmoji(discordEmoji(), query())
				.slice(0, SEARCH_LIMIT)
				.map((entry) => codepointsOf(entry.surrogates));
		}

		const samples = SAMPLE_EMOJI.map((sample) => sample.codepoints);

		return [...new Set([...samples, ...Object.keys(props.pack.emoji)])];
	});

	onSettled(() => {
		void loadEmoji().then(setDiscordEmoji);
	});

	function cellTitle(codepoints: string): string {
		const name = names().get(codepoints);

		return `${name ? `:${name}: ` : ''}${codepoints}: click to choose a picture`;
	}

	function put(set: EmojiSet) {
		for (const list of LISTS) {
			for (const codepoints of Object.keys(set[list])) {
				const previous = props.pack[list][codepoints];

				if (previous) {
					URL.revokeObjectURL(previous.url);
				}
			}
		}

		edit(props.pack, (pack) => {
			Object.assign(pack.emoji, set.emoji);
			Object.assign(pack.animated, set.animated);
		});
	}

	async function add(files: DroppedFile[], codepoints?: string) {
		setLine('Reading the pictures…');

		const match = emojiMatcher(await loadEmoji());
		const set = await emojiSetIn(files, {
			match: codepoints ? () => codepoints : match,
			progress: (done, all) => setLine(`${done} of ${all} emoji…`),
		});

		put(set);
		setLine(setSummary(set));
	}

	async function take(files: Promise<DroppedFile[]>, codepoints?: string) {
		try {
			const listed = await files;

			if (listed.length > 0) {
				await add(listed, codepoints);
			}
		} catch (failure) {
			setLine(`Couldn't read that: ${(failure as Error).message}`);
		}
	}

	function choose(files: Promise<File[]>, codepoints?: string) {
		void take(files.then(chosenFiles), codepoints);
	}

	function glyph(codepoints: string): string {
		return String.fromCodePoint(
			...codepoints.split('-').map((part) => Number.parseInt(part, 16)),
		);
	}

	function countLine(): string {
		const still = Object.keys(props.pack.emoji).length;
		const animated = Object.keys(props.pack.animated).length;

		return animated > 0 ? `${still} emoji, ${animated} animated` : `${still} emoji`;
	}

	function remove(codepoints: string) {
		for (const list of LISTS) {
			const current = props.pack[list][codepoints];

			if (current) {
				URL.revokeObjectURL(current.url);
				edit(props.pack, (pack) => {
					delete pack[list][codepoints];
				});
			}
		}
	}

	function drop(event: DragEvent) {
		event.preventDefault();
		setOver(false);
		void take(droppedFiles(event));
	}

	function image(codepoints: string): string | undefined {
		return props.pack.animated[codepoints]?.url ?? props.pack.emoji[codepoints]?.url;
	}

	return (
		<>
			<Details addon={props.pack}>
				<Field label='Pictures by' stacked>
					<input
						class='builder-input'
						placeholder='Who drew them, and the licence when it asks for credit'
						value={props.pack.credit}
						onInput={(event) =>
							edit(props.pack, (pack) => (pack.credit = event.currentTarget.value))
						}
					/>
				</Field>
			</Details>
			<Section title='Pictures' meta={countLine()} wide>
				<button
					class={['builder-drop', { over: over() }]}
					type='button'
					onClick={() => choose(pickFiles(SETS, true))}
					onDragOver={(event) => {
						event.preventDefault();
						setOver(true);
					}}
					onDragLeave={() => setOver(false)}
					onDrop={drop}
				>
					Drop a folder, a zip or pictures here, or click to choose
					<span class='builder-meta'>
						Noto, OpenMoji, Twemoji and Fluent work as they are. Name your own after the
						emoji: grinning.png, 1f600.svg
					</span>
				</button>
				<div class='drop-choices'>
					<Button variant='secondary' size='sm' onClick={() => choose(pickFolder())}>
						Choose a folder
					</Button>
				</div>
				<p class='builder-meta' role='status'>
					{line()}
				</p>
				<input
					class='pg-input emoji-find'
					placeholder="Find any of Discord's emoji by name"
					value={query()}
					onInput={(event) => setQuery(event.currentTarget.value)}
				/>
				<div class='emoji-grid'>
					<For each={shown().slice(0, SHOWN_EMOJI)}>
						{(codepoints) => (
							<div class='picture-cell'>
								<button
									type='button'
									class='emoji-cell'
									title={cellTitle(codepoints)}
									onClick={() => choose(pickFiles(IMAGES, false), codepoints)}
								>
									<Show
										when={image(codepoints)}
										fallback={<span>{glyph(codepoints)}</span>}
									>
										{(url) => <img src={url()} alt={glyph(codepoints)} />}
									</Show>
								</button>
								<Show when={image(codepoints)}>
									<RemoveButton
										label={`Put Discord's ${glyph(codepoints)} back`}
										onClick={() => remove(codepoints)}
									/>
								</Show>
							</div>
						)}
					</For>
				</div>
				<Show when={shown().length > SHOWN_EMOJI}>
					<p class='builder-meta'>
						Showing {SHOWN_EMOJI} of {shown().length}. Search for the rest.
					</p>
				</Show>
			</Section>
		</>
	);
}
