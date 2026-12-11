import './phoenix.css';

import { For, Match, Show, Switch, createEffect, createSignal } from 'solid-js';

import type { PhoenixNode } from '~/playground/engine/preview';

import {
	iconTint,
	isHidden,
	isIcon,
	isPicture,
	isText,
	pictureSource,
	spans,
	styleOf,
	visibleChildren,
} from './phoenix-style';
import { LottieView } from './lottie-view';
import { RiveView } from './rive-view';
import { rememberNode } from './phoenix-inspector';

export type PhoenixViewProps = { node: PhoenixNode };

function stickToEnd(element: HTMLElement): () => void {
	function pin() {
		element.scrollTop = element.scrollHeight;
	}

	const observer = new ResizeObserver(pin);

	for (const child of element.children) {
		observer.observe(child);
	}

	observer.observe(element);
	pin();

	return () => observer.disconnect();
}

function PhoenixText(props: PhoenixViewProps) {
	return (
		<span
			class='phoenix-text'
			style={styleOf(props.node)}
			ref={(element) => rememberNode(element, props.node)}
		>
			<For each={spans(props.node)} keyed={false}>
				{(span) => (
					<Show
						when={span().image}
						fallback={
							<span
								style={{
									color: span().color,
									'font-weight': span().bold ? '700' : undefined,
									'font-family': span().monospace ? 'var(--mono)' : undefined,
									background: span().background,
								}}
							>
								{span().text}
							</span>
						}
					>
						{(image) => <img class='phoenix-emoji' src={image()} alt='' />}
					</Show>
				)}
			</For>
		</span>
	);
}

function PhoenixIcon(props: PhoenixViewProps) {
	const source = () => pictureSource(props.node);

	return (
		<div
			class={['phoenix-icon', { 'phoenix-icon-missing': !source() }]}
			ref={(element) => rememberNode(element, props.node)}
			style={`${styleOf(props.node)};--icon-tint:${iconTint(props.node) ?? '#abacb2'};--icon-source:${source() ? `url("${source()}")` : 'none'}`}
		/>
	);
}

function PhoenixBox(props: PhoenixViewProps) {
	const [element, setElement] = createSignal<HTMLDivElement>();
	const scrim = () =>
		typeof props.node.props.scrimColor === 'string'
			? `;--scrim:${props.node.props.scrimColor}`
			: '';

	createEffect(
		() => [element(), props.node.props.stickToEnd === true] as const,
		([target, sticks]) => (target && sticks ? stickToEnd(target) : undefined),
	);

	return (
		<div
			class={[
				`phoenix-${props.node.kind}`,
				{
					'phoenix-paging': props.node.props.paging === true,
					'phoenix-page-sheet': props.node.props.presentation === 'pageSheet',
					'phoenix-fit-sheet':
						props.node.kind === 'sheet' && props.node.props.fit === true,
				},
			]}
			style={`${styleOf(props.node)}${scrim()}`}
			data-phoenix-id={
				typeof props.node.props.accessibilityId === 'string'
					? props.node.props.accessibilityId
					: undefined
			}
			ref={(target) => {
				rememberNode(target, props.node);
				setElement(target);
			}}
		>
			<For each={visibleChildren(props.node)} keyed={false}>
				{(child) => <PhoenixView node={child()} />}
			</For>
		</div>
	);
}

/**
 * Draws one node of core's Phoenix tree, and its children, as Discord would.
 * @param props The node.
 * @returns The drawn node.
 */
export function PhoenixView(props: PhoenixViewProps) {
	const node = () => props.node;

	return (
		<Switch fallback={<PhoenixBox node={node()} />}>
			<Match when={isHidden(node())}>{null}</Match>
			<Match when={isText(node())}>
				<PhoenixText node={node()} />
			</Match>
			<Match when={node().kind === 'lottie'}>
				<LottieView
					src={pictureSource(node())}
					loop={node().props.loop !== false}
					style={styleOf(node())}
				/>
			</Match>
			<Match when={node().kind === 'rive'}>
				<RiveView props={node().props} style={styleOf(node())} />
			</Match>
			<Match when={node().kind === 'player' && pictureSource(node())}>
				{(source) => (
					<video
						class='phoenix-player'
						src={source()}
						style={styleOf(node())}
						autoplay
						loop={node().props.loop !== false}
						playsinline
						muted={node().props.muted !== false}
					/>
				)}
			</Match>
			<Match when={isIcon(node())}>
				<PhoenixIcon node={node()} />
			</Match>
			<Match when={isPicture(node()) && pictureSource(node())}>
				{(source) => (
					<img
						class='phoenix-picture'
						style={styleOf(node())}
						src={source()}
						alt=''
						ref={(element) => rememberNode(element, node())}
					/>
				)}
			</Match>
			<Match when={isPicture(node())}>
				<div class='phoenix-picture phoenix-picture-hidden' style={styleOf(node())} />
			</Match>
		</Switch>
	);
}
