import { For, Show } from 'solid-js';

import { list, type Action, type Context, type Message, type Report, type World } from './report';
import { Icon } from './icon';
import { discordString } from '../discord-strings/strings';

export type MessageMenuProps = { report: Report; world: World; messageId: string; ctx: Context };

type RowsProps = { entries: Action[]; kind: string; message: Message; ctx: Context };
type NativeRowProps = { title: string; icon: string; danger?: boolean };

const NATIVE: [string, string][] = [
	['Reply', 'ic_mana_chat'],
	['Forward', 'ic_mana_chat_arrow_right'],
	['Create Thread', 'ic_mana_thread'],
	['Copy Text', 'ic_mana_copy'],
	['Mark Unread', 'ic_mana_chat_mark_unread'],
	['Pin Message', 'ic_mana_pin'],
	['Apps', 'ic_mana_apps'],
];

const REACTIONS = ['👍', '❤️', '😂', '🎉', '👀', '+'];

function NativeRow(props: NativeRowProps) {
	return (
		<div class={['menu-row', 'native', { danger: props.danger }]}>
			<Icon name={props.icon} size={18} />
			<span>
				{props.title === 'Reply'
					? discordString('NOTIFICATION_REPLY', 'Reply')
					: props.title}
			</span>
		</div>
	);
}

function Rows(props: RowsProps) {
	function choose(entry: Action) {
		props.ctx.closeMenu();
		props.ctx.push({ kind: props.kind, index: entry.index, message: props.message.id });
	}

	return (
		<For each={props.entries} keyed={(entry) => entry.index}>
			{(entry) => (
				<div
					class={['menu-row', { danger: entry().danger }]}
					role='presentation'
					onClick={() => choose(entry())}
				>
					<Icon name={entry().icon} size={18} />
					<span>{entry().labels?.[props.message.id] ?? entry().label}</span>
				</div>
			)}
		</For>
	);
}

/**
 * The long-press menu for one message: reactions, Discord's own rows and every action plugins add, in their places.
 * @param props The report, world, message id and context.
 * @returns The menu sheet, or nothing when the message is gone.
 */
export function MessageMenu(props: MessageMenuProps) {
	const message = () =>
		list(props.world.messages).find((candidate) => candidate.id === props.messageId);

	return (
		<Show when={message()}>
			{(found) => {
				const visible = (entries: Action[]) =>
					entries.filter((entry) => !entry.hidden?.[found().id]);
				const actions = () => list(props.report.actions);
				const top = () => visible(actions().filter((entry) => entry.place === 'top'));
				const beforeDelete = () =>
					visible(actions().filter((entry) => entry.place === 'before_delete'));
				const rest = () =>
					visible(
						actions().filter(
							(entry) => entry.place !== 'top' && entry.place !== 'before_delete',
						),
					);
				const menu = () => visible(list(props.report.menu_actions));
				const own = () => found().author.id === props.world.me;

				return (
					<div
						class='backdrop'
						role='presentation'
						onClick={(event) =>
							event.target === event.currentTarget && props.ctx.closeMenu()
						}
					>
						<div class='sheet menu'>
							<div class='grabber' />
							<div class='menu-reactions'>
								<For each={REACTIONS}>
									{(emoji) => <span class='menu-reaction'>{emoji}</span>}
								</For>
							</div>
							<Show when={top().length > 0}>
								<div class='menu-card'>
									<Rows
										entries={top()}
										kind='action'
										message={found()}
										ctx={props.ctx}
									/>
								</div>
							</Show>
							<div class='menu-card'>
								<For each={NATIVE}>
									{([title, icon]) => <NativeRow title={title} icon={icon} />}
								</For>
							</div>
							<Show when={rest().length + menu().length > 0}>
								<div class='menu-card'>
									<Rows
										entries={rest()}
										kind='action'
										message={found()}
										ctx={props.ctx}
									/>
									<Rows
										entries={menu()}
										kind='menu'
										message={found()}
										ctx={props.ctx}
									/>
								</div>
							</Show>
							<Show when={beforeDelete().length > 0 || own()}>
								<div class='menu-card'>
									<Rows
										entries={beforeDelete()}
										kind='action'
										message={found()}
										ctx={props.ctx}
									/>
									<Show when={own()}>
										<NativeRow
											title='Delete Message'
											icon='ic_mana_trash'
											danger
										/>
									</Show>
								</div>
							</Show>
						</div>
					</div>
				);
			}}
		</Show>
	);
}
