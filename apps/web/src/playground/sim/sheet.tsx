import { For, Match, Show, Switch } from 'solid-js';
import type { JSX } from '@solidjs/web';

import {
	css,
	list,
	nameOf,
	type SheetButton,
	type SheetEntry,
	type SheetItem,
	type World,
} from './report';
import { Avatar, Markdown } from './parts';
import { Icon } from './icon';

// UNKNOWN: a sheet button carries whatever value the plugin gave it, and inputs send their text.
export type Act = (action: string, value?: unknown) => void;

export type SheetProps = { entry: SheetEntry; world?: World; act: Act; dismiss: () => void };

type ButtonProps = { button: SheetButton; act: Act };
type ItemProps = { item: SheetItem | string | null; act: Act; world?: World };
type FieldProps = { spec: SheetItem; act: Act };
type SpecProps = { spec: SheetItem; act: Act; world?: World };
type FieldEvent = KeyboardEvent & { currentTarget: HTMLInputElement | HTMLTextAreaElement };

const NAMED_COLORS = new Set(['primary', 'muted', 'link', 'positive', 'danger']);
const AREAS = ['header', 'items', 'footer'] as const;

function ButtonView(props: ButtonProps) {
	return (
		<button
			class={['sheet-button', props.button.style ?? 'secondary']}
			type='button'
			onClick={() =>
				props.act(props.button.action ?? props.button.label ?? '', props.button.value)
			}
		>
			{props.button.label ?? props.button.title ?? props.button.content ?? ''}
		</button>
	);
}

function Field(props: FieldProps) {
	const action = () => props.spec.action ?? 'input';

	function submit(event: FieldEvent) {
		if (event.key !== 'Enter' || event.shiftKey) {
			return;
		}

		event.preventDefault();
		props.act(action(), event.currentTarget.value);
	}

	return (
		<label class='sheet-input'>
			<Show when={props.spec.label}>
				<span class='sheet-input-label'>{props.spec.label}</span>
			</Show>
			<Show
				when={props.spec.multiline}
				fallback={
					<input
						placeholder={props.spec.placeholder ?? ''}
						value={props.spec.value ?? ''}
						onKeyDown={submit}
						onChange={(event) => props.act(action(), event.currentTarget.value)}
					/>
				}
			>
				<textarea
					placeholder={props.spec.placeholder ?? ''}
					value={props.spec.value ?? ''}
					onKeyDown={submit}
					onChange={(event) => props.act(action(), event.currentTarget.value)}
				/>
			</Show>
		</label>
	);
}

function ItemView(props: ItemProps) {
	const spec = () => (props.item && typeof props.item === 'object' ? props.item : null);

	return (
		<Show
			when={spec()}
			fallback={
				<div class='sheet-text'>{typeof props.item === 'string' ? props.item : ''}</div>
			}
		>
			{(found) => <Item spec={found()} act={props.act} world={props.world} />}
		</Show>
	);
}

function Item(props: SpecProps) {
	const type = () => props.spec.type;
	const color = () =>
		props.spec.color && !NAMED_COLORS.has(props.spec.color) ? css(props.spec.color) : undefined;
	const author = () =>
		props.spec.message?.author ??
		props.spec.author ??
		(props.world ? props.world.users?.[props.world.me] : undefined);
	const children = () => list(props.spec.items ?? props.spec.children);

	return (
		<Switch fallback={<div class='sheet-unknown'>{type() ?? 'item'}</div>}>
			<Match when={type() === 'heading'}>
				<div
					class='sheet-heading'
					data-color={props.spec.color}
					style={{
						color: color(),
						'text-align': props.spec.align as JSX.CSSProperties['text-align'],
					}}
				>
					{props.spec.text ?? ''}
				</div>
			</Match>
			<Match when={type() === 'text'}>
				<Markdown
					text={props.spec.text ?? ''}
					world={props.world}
					extra='sheet-text'
					color={props.spec.color}
					align={props.spec.align}
				/>
			</Match>
			<Match when={type() === 'code'}>
				<pre class='sheet-code'>{props.spec.text ?? ''}</pre>
			</Match>
			<Match when={type() === 'message'}>
				<div class='sheet-message'>
					<Avatar user={author()} size={32} />
					<div>
						<div class='author'>{nameOf(author())}</div>
						<Markdown
							text={
								props.spec.message?.content ??
								props.spec.content ??
								props.spec.text ??
								''
							}
							world={props.world}
						/>
					</div>
				</div>
			</Match>
			<Match when={type() === 'divider'}>
				<hr class='sheet-divider' />
			</Match>
			<Match when={type() === 'spacer'}>
				<div style={{ height: `${props.spec.size ?? 8}px` }} />
			</Match>
			<Match when={type() === 'image' || type() === 'video'}>
				<img
					class='sheet-image'
					src={props.spec.url ?? props.spec.uri ?? ''}
					alt={props.spec.label ?? ''}
					style={{ height: props.spec.height ? `${props.spec.height}px` : undefined }}
				/>
			</Match>
			<Match when={type() === 'icon'}>
				<Icon
					name={props.spec.icon ?? props.spec.name}
					size={props.spec.size ?? 24}
					color={props.spec.color}
				/>
			</Match>
			<Match when={type() === 'attachment'}>
				<div class='sheet-attachment'>
					{props.spec.name ?? props.spec.filename ?? 'attachment'}
				</div>
			</Match>
			<Match when={type() === 'web'}>
				<div class='sheet-web'>Web view: {props.spec.source ?? props.spec.url ?? ''}</div>
			</Match>
			<Match when={type() === 'input'}>
				<Field spec={props.spec} act={props.act} />
			</Match>
			<Match when={type() === 'button'}>
				<ButtonView button={props.spec} act={props.act} />
			</Match>
			<Match when={type() === 'buttons'}>
				<div class={props.spec.direction === 'row' ? 'sheet-row' : 'sheet-buttons'}>
					<For each={list(props.spec.buttons)}>
						{(button) => <ButtonView button={button} act={props.act} />}
					</For>
				</div>
			</Match>
			<Match when={type() === 'row' || type() === 'column'}>
				<div class={type() === 'row' ? 'sheet-row' : 'sheet-column'}>
					<For each={children()}>
						{(child) => <ItemView item={child} act={props.act} world={props.world} />}
					</For>
				</div>
			</Match>
		</Switch>
	);
}

/**
 * A bottom sheet a plugin opened: its title, then header, items and footer, each item reporting actions back.
 * @param props The sheet, the world, the action handler and the dismiss handler.
 * @returns The sheet over its backdrop.
 */
export function Sheet(props: SheetProps) {
	const spec = () => props.entry.spec ?? {};
	const areas = () =>
		AREAS.map((key) => ({ key, items: list(spec()[key]) })).filter(
			(area) => area.items.length > 0,
		);

	return (
		<div
			class='backdrop'
			role='presentation'
			onClick={(event) =>
				event.target === event.currentTarget &&
				spec().dismissable !== false &&
				props.dismiss()
			}
		>
			<div class={['sheet', { expanded: spec().expanded, compact: spec().compact }]}>
				<Show when={spec().grabber !== false}>
					<div class='grabber' />
				</Show>
				<Show when={spec().title}>
					<div class='sheet-title'>{spec().title}</div>
				</Show>
				<For each={areas()}>
					{(area) => (
						<div class={`sheet-${area.key}`}>
							<For each={area.items}>
								{(item) => (
									<ItemView item={item} act={props.act} world={props.world} />
								)}
							</For>
						</div>
					)}
				</For>
			</div>
		</div>
	);
}
