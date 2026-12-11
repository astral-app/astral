import '~/playground/studio.css';

import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import { loadEmoji, searchEmoji, type EmojiEntry } from '~/playground/discord-data/emoji';

import { SAMPLE_EMOJI, emojiCodepoints, type EmojiPack } from './emoji-pack';
import { pickFiles, readFile } from './icon-pack';
import { Details, Section } from './parts';
import { edit } from './editable';

export type EmojiPackBuilderProps = { pack: EmojiPack };

const IMAGE = /\.(png|webp|gif)$/i;
const STILL = /\.png$/i;
const ACCEPT = 'image/png,image/webp,image/gif';
const SEARCH_LIMIT = 96;

function codepointsOf(surrogates: string): string {
	const parts: string[] = [];
	let index = 0;

	while (index < surrogates.length) {
		const point = surrogates.codePointAt(index) ?? 0;

		parts.push(point.toString(16));
		index += point > 0xffff ? 2 : 1;
	}

	return parts.join('-');
}

function droppedImages(event: DragEvent): File[] {
	return [...(event.dataTransfer?.files ?? [])].filter((file) => IMAGE.test(file.name));
}

function imageType(file: File): string {
	return file.type || (STILL.test(file.name) ? 'image/png' : 'image/webp');
}

/**
 * The emoji pack form: details, a drop zone for images named by codepoints, and a grid of them.
 * @param props The emoji pack, a store made by `editable`.
 * @returns The builder.
 */
export function EmojiPackBuilder(props: EmojiPackBuilderProps) {
	const [over, setOver] = createSignal(false);
	const [query, setQuery] = createSignal('');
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

		return `${name ? `:${name}: ` : ''}${codepoints}: click to choose an image, right-click to remove`;
	}

	async function replaceOne(codepoints: string) {
		const [file] = await pickFiles(ACCEPT, false);

		if (!file) {
			return;
		}

		const list = STILL.test(file.name) ? 'emoji' : 'animated';
		const packed = await readFile(file, imageType(file));
		const previous = props.pack[list][codepoints];

		if (previous) {
			URL.revokeObjectURL(previous.url);
		}

		edit(props.pack, (pack) => (pack[list][codepoints] = packed));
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

	async function addFiles(files: File[]) {
		for (const file of files) {
			const codepoints = emojiCodepoints(file.name);

			if (!codepoints) {
				continue;
			}

			const list = STILL.test(file.name) ? 'emoji' : 'animated';
			const previous = props.pack[list][codepoints];

			if (previous) {
				URL.revokeObjectURL(previous.url);
			}

			const packed = await readFile(file, imageType(file));

			edit(props.pack, (pack) => (pack[list][codepoints] = packed));
		}
	}

	function remove(event: MouseEvent, codepoints: string) {
		event.preventDefault();

		for (const list of ['emoji', 'animated'] as const) {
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
		void addFiles(droppedImages(event));
	}

	function image(codepoints: string): string | undefined {
		return props.pack.animated[codepoints]?.url ?? props.pack.emoji[codepoints]?.url;
	}

	return (
		<>
			<Details addon={props.pack} />
			<Section title='Images' meta={countLine()} wide>
				<button
					class={['builder-drop', { over: over() }]}
					type='button'
					onClick={async () => addFiles(await pickFiles(ACCEPT, true))}
					onDragOver={(event) => {
						event.preventDefault();
						setOver(true);
					}}
					onDragLeave={() => setOver(false)}
					onDrop={drop}
				>
					Drop images here or click to choose
					<span class='builder-meta'>
						Named by the emoji's codepoints: 1f600.png, animated 1f600.webp
					</span>
				</button>
				<input
					class='pg-input emoji-find'
					placeholder="Find any of Discord's emoji by name"
					value={query()}
					onInput={(event) => setQuery(event.currentTarget.value)}
				/>
				<div class='emoji-grid'>
					<For each={shown()}>
						{(codepoints) => (
							<button
								type='button'
								class='emoji-cell'
								title={cellTitle(codepoints)}
								onClick={() => void replaceOne(codepoints)}
								onContextMenu={(event) => remove(event, codepoints)}
							>
								<Show
									when={image(codepoints)}
									fallback={<span>{glyph(codepoints)}</span>}
								>
									{(url) => <img src={url()} alt={glyph(codepoints)} />}
								</Show>
							</button>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}
