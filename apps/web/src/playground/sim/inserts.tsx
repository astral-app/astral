import { For, Match, Show, Switch } from 'solid-js';

import { leafOf, placed, textStyle, viewStyle, type Group, type Press } from './insert';
import { css, list, type Context, type Insert, type InsertSpec } from './report';
import { LottieView } from './lottie-view';
import { RiveView } from './rive-view';
import { Icon } from './icon';

type InsertsProps = { specs?: InsertSpec[]; press: Press };
type NodeProps = { spec: InsertSpec; press: Press };
type GroupProps = { group: Group; press: Press };
type InsertAreaProps = { entries: Insert[]; ctx: Context; extra: string; message?: string };

function TextNode(props: NodeProps) {
	return (
		<span
			class={['insert-text', { pressable: Boolean(props.spec.action) }]}
			style={textStyle(props.spec)}
			aria-label={props.spec.label}
			role='presentation'
			onClick={(event) => activate(props, event)}
		>
			<Show when={list(props.spec.runs).length > 0} fallback={props.spec.text ?? ''}>
				<For each={list(props.spec.runs)}>
					{(run) => (
						<span
							style={{
								color: run.color === undefined ? undefined : css(run.color),
								'font-weight': run.bold ? '600' : undefined,
								'font-style': run.italic ? 'italic' : undefined,
								'text-decoration': run.underline ? 'underline' : undefined,
							}}
						>
							{run.text ?? ''}
						</span>
					)}
				</For>
			</Show>
		</span>
	);
}

function activate(props: NodeProps, event: MouseEvent) {
	if (!props.spec.action) {
		return;
	}

	event.stopPropagation();
	props.press(props.spec.action);
}

function InsertNode(props: NodeProps) {
	const leaf = () => leafOf(props.spec);
	const steps = () => props.spec.steps ?? 100;

	return (
		<Switch
			fallback={
				<div
					class={['insert-view', { pressable: Boolean(props.spec.action) }]}
					style={viewStyle(props.spec, Boolean(props.spec.row))}
					aria-label={props.spec.label}
					role='presentation'
					onClick={(event) => activate(props, event)}
				>
					<Inserts specs={props.spec.children} press={props.press} />
				</div>
			}
		>
			<Match when={leaf() === 'text'}>
				<TextNode spec={props.spec} press={props.press} />
			</Match>
			<Match
				when={leaf() === 'image' && props.spec.icon && !/^https?:/.test(props.spec.icon)}
			>
				<Icon
					name={props.spec.icon}
					size={props.spec.width ?? props.spec.height ?? 20}
					color={props.spec.color}
				/>
			</Match>
			<Match when={leaf() === 'image'}>
				<img
					class={['insert-image', { pressable: Boolean(props.spec.action) }]}
					src={props.spec.uri ?? props.spec.icon ?? ''}
					alt={props.spec.label ?? ''}
					style={`${viewStyle(props.spec, true)};object-fit:${props.spec.cover ? 'cover' : 'contain'}`}
					role='presentation'
					onClick={(event) => activate(props, event)}
				/>
			</Match>
			<Match when={leaf() === 'slider'}>
				<input
					class='insert-slider'
					type='range'
					min='0'
					max={steps()}
					value={Math.round((props.spec.value ?? 0) * steps())}
					style={viewStyle(props.spec, true)}
					aria-label={props.spec.label}
					onChange={(event) =>
						props.press(
							props.spec.action ?? 'slider',
							Number(event.currentTarget.value) / steps(),
						)
					}
				/>
			</Match>
			<Match
				when={leaf() === 'placeholder' && props.spec.type === 'lottie' && props.spec.uri}
			>
				{(uri) => (
					<LottieView src={uri()} style={`${viewStyle(props.spec, true)};z-index:auto`} />
				)}
			</Match>
			<Match
				when={leaf() === 'placeholder' && props.spec.type === 'player' && props.spec.uri}
			>
				{(uri) => (
					<video
						class='insert-player'
						src={uri()}
						style={`${viewStyle(props.spec, true)};object-fit:${props.spec.cover ? 'cover' : 'contain'}`}
						autoplay
						loop
						playsinline
						muted={props.spec.muted ?? false}
					/>
				)}
			</Match>
			<Match
				when={
					leaf() === 'placeholder' &&
					props.spec.type === 'native' &&
					props.spec.kind === 'rive'
				}
			>
				<RiveView props={props.spec.props ?? {}} style={viewStyle(props.spec, true)} />
			</Match>
			<Match
				when={
					leaf() === 'placeholder' &&
					props.spec.type === 'native' &&
					props.spec.kind === 'ring'
				}
			>
				<div
					class='insert-ring'
					style={viewStyle(props.spec, true)}
					role='progressbar'
					aria-label={props.spec.label}
				/>
			</Match>
			<Match when={leaf() === 'placeholder'}>
				<div class='insert-placeholder' style={viewStyle(props.spec, true)}>
					{props.spec.kind ?? props.spec.type}
				</div>
			</Match>
		</Switch>
	);
}

function GroupView(props: GroupProps) {
	const members = () => (
		<div
			class='insert-view'
			style={viewStyle(props.group.style, Boolean(props.group.style.row))}
		>
			<For each={props.group.members}>
				{(member) => <InsertNode spec={member} press={props.press} />}
			</For>
		</div>
	);

	return (
		<Show when={props.group.frame} fallback={members()}>
			{(frame) => (
				<div class='insert-view' style={viewStyle(frame(), Boolean(frame().row))}>
					{members()}
				</div>
			)}
		</Show>
	);
}

/**
 * Draws a plugin's view tree, gathering grouped nodes into their shared view.
 * @param props The nodes and the handler their actions call.
 * @returns The views.
 */
export function Inserts(props: InsertsProps) {
	return (
		<For each={placed(props.specs)}>
			{(item) =>
				item.kind === 'single' ? (
					<InsertNode spec={item.spec} press={props.press} />
				) : (
					<GroupView group={item} press={props.press} />
				)
			}
		</For>
	);
}

/**
 * The views plugins insert at one place on a screen, each reporting its actions back to the plugin.
 * @param props The inserts, the context, the area's class and the message they belong to.
 * @returns The area.
 */
export function InsertArea(props: InsertAreaProps) {
	return (
		<div class={props.extra}>
			<For each={props.entries} keyed={(entry) => entry.index}>
				{(entry) => (
					<Inserts
						specs={entry().nodes}
						press={(action, value) =>
							props.ctx.push({
								kind: 'insert',
								index: entry().index,
								selector: entry().selector,
								message: props.message,
								action,
								value,
							})
						}
					/>
				)}
			</For>
		</div>
	);
}
