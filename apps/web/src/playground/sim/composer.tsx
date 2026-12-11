import { For, Show, createSignal } from 'solid-js';

import { loadEmoji, replaceShortcodes } from '~/playground/discord-data/emoji';
import { discordString } from '~/playground/discord-strings/strings';

import {
	decorations,
	insertsAt,
	list,
	relabel,
	type Context,
	type Report,
	type World,
} from './report';
import { EmojiPicker } from './emoji-picker';
import { InsertArea } from './inserts';
import { Decorated } from './parts';
import { Icon } from './icon';

export type ComposerProps = { report: Report; world: World; ctx: Context };

/**
 * The message composer: slash command suggestions, docked inserts, plugin buttons and the send button.
 * @param props The report, world and context.
 * @returns The composer.
 */
export function Composer(props: ComposerProps) {
	const [draft, setDraft] = createSignal('');
	const [picking, setPicking] = createSignal(false);
	const placeholderKey = () => `composer.placeholder:${props.world.channel.id}`;
	const typed = () => draft() || (props.report.composer_text ?? '');
	const dock = () => insertsAt(props.report, 'dock');
	const placeholderDecorations = () => decorations(props.report, placeholderKey());
	const buttons = () =>
		list(props.report.composer_buttons).filter((button) => button.visible !== false);

	function suggestions() {
		const text = typed();

		if (!text.startsWith('/') || text.includes(' ')) {
			return [];
		}

		return list(props.report.commands).filter((command) =>
			command.name.startsWith(text.slice(1)),
		);
	}

	async function send() {
		const value = typed();

		setDraft('');
		setPicking(false);

		if (value.trim()) {
			props.ctx.push({ kind: 'send', text: replaceShortcodes(value, await loadEmoji()) });
		}
	}

	return (
		<div class='composer-wrap'>
			<Show when={suggestions().length > 0}>
				<div class='command-picker'>
					<For each={suggestions()} keyed={(command) => command.name}>
						{(command) => (
							<button
								type='button'
								class='command-row'
								onClick={() => setDraft(`/${command().name} `)}
							>
								<span class='command-name'>/{command().name}</span>
								<span class='command-description'>{command().description}</span>
							</button>
						)}
					</For>
				</div>
			</Show>
			<Show when={picking()}>
				<EmojiPicker pick={(emoji) => setDraft(`${typed()}${emoji.surrogates}`)} />
			</Show>
			<Show when={dock().length > 0}>
				<InsertArea entries={dock()} ctx={props.ctx} extra='composer-dock' />
			</Show>
			<div class='composer'>
				<button class='composer-round' type='button'>
					+
				</button>
				<div class='composer-field'>
					<input
						class='composer-input'
						placeholder={relabel(
							props.report,
							placeholderKey(),
							`Message #${props.world.channel.name}`,
						)}
						value={typed()}
						onInput={(event) => setDraft(event.currentTarget.value)}
						onKeyDown={(event) => {
							if (event.key !== 'Enter' || event.isComposing) {
								return;
							}

							event.preventDefault();
							void send();
						}}
					/>
					<Show when={placeholderDecorations().length > 0 && !typed()}>
						<div class='composer-placeholder'>
							<Decorated specs={placeholderDecorations()}>
								<span />
							</Decorated>
						</div>
					</Show>
					<div class='composer-controls'>
						<InsertArea
							entries={insertsAt(props.report, 'composer')}
							ctx={props.ctx}
							extra='composer-inserts'
						/>
						<For each={buttons()} keyed={(button) => button.index}>
							{(button) => (
								<button
									class='composer-icon plugin'
									type='button'
									title={button().label}
									onClick={() =>
										props.ctx.push({
											kind: 'composer_button',
											index: button().index,
										})
									}
								>
									<Icon
										name={button().icon}
										size={20}
										color={button().color ?? 'text'}
									/>
								</button>
							)}
						</For>
						<button
							class={['composer-icon', { active: picking() }]}
							type='button'
							aria-label='Emoji'
							onClick={() => setPicking(!picking())}
						>
							☺
						</button>
					</div>
				</div>
				<button
					class={['composer-round', typed() ? 'send' : 'mic']}
					type='button'
					aria-label={typed() ? discordString('SEND', 'Send') : 'Voice message'}
					onClick={() => void send()}
				>
					{typed() ? '➤' : '🎙'}
				</button>
			</div>
		</div>
	);
}
