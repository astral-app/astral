import '~/playground/studio.css';

import { For, Show } from 'solid-js';

import { CODEPOINTS, SAMPLE_EMOJI, emojiUrl, isTemplate, type EmojiPack } from './emoji-pack';
import { Details, Field, Section } from './parts';
import { edit } from './editable';

export type EmojiPackBuilderProps = { pack: EmojiPack };

type UrlKey = 'static' | 'animated';

/**
 * The emoji pack form: details, the image URL templates, and a grid of sample emoji.
 * @param props The emoji pack, a store made by `editable`.
 * @returns The builder.
 */
export function EmojiPackBuilder(props: EmojiPackBuilderProps) {
	function urlInput(key: UrlKey, placeholder: string) {
		return (
			<input
				class={[
					'builder-input',
					{ invalid: props.pack[key] !== '' && !isTemplate(props.pack[key]) },
				]}
				placeholder={placeholder}
				value={props.pack[key]}
				onInput={(event) =>
					edit(props.pack, (pack) => (pack[key] = event.currentTarget.value.trim()))
				}
			/>
		);
	}

	return (
		<>
			<Details addon={props.pack} />
			<Section
				title='Images'
				help={`Discord asks the pack for every emoji by its codepoints, lowercase and joined with dashes. Put ${CODEPOINTS} where they go in the URL.`}
			>
				<Field label='Static URL'>
					{urlInput('static', `https://…/${CODEPOINTS}.png`)}
				</Field>
				<Field label='Animated URL'>
					{urlInput('animated', `https://…/${CODEPOINTS}.webp (optional)`)}
				</Field>
			</Section>
			<Section
				title='Preview'
				help="The phone's chat runs Discord's real screen through astral's emoji rewrite with this pack."
			>
				<div class='emoji-grid'>
					<For each={SAMPLE_EMOJI} keyed={(sample) => sample.codepoints}>
						{(sample) => (
							<div class='emoji-cell' title={sample().codepoints}>
								<Show
									when={emojiUrl(props.pack.static, sample().codepoints)}
									fallback={<span>{sample().glyph}</span>}
								>
									{(url) => <img src={url()} alt={sample().glyph} />}
								</Show>
							</div>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}
