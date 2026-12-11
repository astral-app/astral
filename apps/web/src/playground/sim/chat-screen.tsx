import { For, Show, createEffect } from 'solid-js';

import {
	css,
	decorations,
	insertsAt,
	list,
	nameOf,
	relabel,
	type Context,
	type Message,
	type Report,
	type World,
} from './report';
import { Avatar, Decorated, Markdown, NavBar } from './parts';
import { InsertArea } from './inserts';
import { Composer } from './composer';

export type ChatScreenProps = { report: Report; world: World; ctx: Context };

type MessageRowProps = {
	message: Message;
	report: Report;
	world: World;
	ctx: Context;
	grouped: boolean;
};

/** Within this many pixels of the bottom, new messages keep the chat scrolled to the end. */
const PIN_SLACK = 24;

function MessageRow(props: MessageRowProps) {
	const style = () => props.report.backgrounds?.[props.message.id];
	const mentioned = () => list(props.message.mentions).some((user) => user.id === props.world.me);
	const extra = () => insertsAt(props.report, 'message', props.message.id);
	const authorKey = () => `message.author:${props.message.id}`;

	function open(event: MouseEvent) {
		event.preventDefault();
		props.ctx.openMenu(props.message.id);
	}

	return (
		<div
			class={[
				'message',
				{ grouped: props.grouped, bubble: style()?.bubble, mentioned: mentioned() },
			]}
			style={{
				background: style() ? css(style()?.color) : undefined,
				'border-radius': style()?.radius === undefined ? undefined : `${style()?.radius}px`,
			}}
			role='presentation'
			onClick={open}
			onContextMenu={open}
		>
			<div class='gutter'>
				<Show when={!props.grouped}>
					<Avatar user={props.message.author} size={40} />
				</Show>
			</div>
			<div class='message-body'>
				<Show when={!props.grouped}>
					<div class='author-line'>
						<Decorated specs={decorations(props.report, authorKey())}>
							<span
								class='author'
								style={{
									color:
										props.message.author.id === props.world.me
											? '#c9cdfb'
											: undefined,
								}}
							>
								{relabel(props.report, authorKey(), nameOf(props.message.author))}
							</span>
						</Decorated>
						<Show when={props.message.author.bot}>
							<span class='app-tag'>APP</span>
						</Show>
						<span class='timestamp'>
							Today at 12:{props.message.timestamp?.slice(14, 16) ?? '00'} PM
						</span>
					</div>
				</Show>
				<Markdown text={props.message.content} world={props.world} />
				<Show when={props.message.ephemeral}>
					<div class='ephemeral-note'>Only you can see this message</div>
				</Show>
				<Show when={extra().length > 0}>
					<InsertArea
						entries={extra()}
						ctx={props.ctx}
						extra='message-inserts'
						message={props.message.id}
					/>
				</Show>
			</div>
		</div>
	);
}

/**
 * The channel: its header, inserts, the message list that follows new messages while scrolled to the end, and the composer.
 * @param props The report, world and context.
 * @returns The screen.
 */
export function ChatScreen(props: ChatScreenProps) {
	let scroller: HTMLDivElement | undefined;
	let pinned = true;
	const channel = () => props.world.channel;
	const messages = () => list(props.world.messages);
	const top = () => insertsAt(props.report, 'header');
	const nameKey = () => `channel.name:${channel().id}`;

	createEffect(
		() => messages().length,
		() => {
			if (scroller && pinned) {
				scroller.scrollTop = scroller.scrollHeight;
			}
		},
	);

	function track(event: Event & { currentTarget: HTMLDivElement }) {
		const element = event.currentTarget;

		pinned = element.scrollHeight - element.scrollTop - element.clientHeight < PIN_SLACK;
	}

	return (
		<div class='screen chat'>
			<NavBar
				back={() => props.ctx.navigate('profile')}
				trailing={
					<button
						class='nav-action'
						type='button'
						aria-label='Members'
						onClick={() => props.ctx.navigate('members')}
					>
						👥
					</button>
				}
			>
				<span class='channel-title'>
					<span class='hash'>#</span>
					<Decorated specs={decorations(props.report, nameKey())}>
						<span>{relabel(props.report, nameKey(), channel().name)}</span>
					</Decorated>
				</span>
			</NavBar>
			<Show when={top().length > 0}>
				<InsertArea entries={top()} ctx={props.ctx} extra='header-inserts' />
			</Show>
			<div class='messages' ref={(element) => (scroller = element)} onScroll={track}>
				<div class='channel-welcome'>
					<div class='welcome-hash'>#</div>
					<div class='welcome-title'>Welcome to #{channel().name}!</div>
					<div class='welcome-text'>
						This is the start of the #{channel().name} channel.
					</div>
				</div>
				<For each={messages()} keyed={(message) => message.id}>
					{(message, index) => (
						<MessageRow
							message={message()}
							report={props.report}
							world={props.world}
							ctx={props.ctx}
							grouped={messages()[index() - 1]?.author?.id === message().author.id}
						/>
					)}
				</For>
			</div>
			<Composer report={props.report} world={props.world} ctx={props.ctx} />
		</div>
	);
}
