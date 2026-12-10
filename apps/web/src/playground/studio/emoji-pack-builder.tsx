import '~/playground/studio.css';

import { For, Show, createMemo, createSignal } from 'solid-js';

import { SAMPLE_EMOJI, emojiCodepoints, type EmojiPack } from './emoji-pack';
import { pickFiles, readFile } from './icon-pack';
import { Details, Section } from './parts';
import { edit } from './editable';

export type EmojiPackBuilderProps = { pack: EmojiPack };

const IMAGE = /\.(png|webp|gif)$/i;
const STILL = /\.png$/i;
const ACCEPT = 'image/png,image/webp,image/gif';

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

	const shown = createMemo(() => {
		const samples = SAMPLE_EMOJI.map((sample) => sample.codepoints);

		return [...new Set([...samples, ...Object.keys(props.pack.emoji)])];
	});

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
				<div class='emoji-grid'>
					<For each={shown()}>
						{(codepoints) => (
							<div
								class='emoji-cell'
								title={`${codepoints}: right-click to remove`}
								onContextMenu={(event) => remove(event, codepoints)}
							>
								<Show
									when={image(codepoints)}
									fallback={<span>{glyph(codepoints)}</span>}
								>
									{(url) => <img src={url()} alt={glyph(codepoints)} />}
								</Show>
							</div>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}
