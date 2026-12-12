import './phoenix.css';

import { For, Match, Show, Switch, createEffect, createSignal } from 'solid-js';

import { type PhoenixFrames, type PhoenixNode, phoenixLayout } from '~/playground/engine/preview';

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
import { childPath, frameStyle, measureTexts, scrollEnd } from './phoenix-layout';
import { rememberNode } from './phoenix-inspector';
import { LottieView } from './lottie-view';
import { RiveView } from './rive-view';

export type PhoenixViewProps = {
	node: PhoenixNode;
	path?: string;
	frames?: () => PhoenixFrames | undefined;
};

type LaidOut = { tree: PhoenixNode; frames: PhoenixFrames };

function placedStyle(props: PhoenixViewProps): string {
	return `${styleOf(props.node)}${frameStyle(props.frames?.()?.[props.path ?? ''])}`;
}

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
			style={placedStyle(props)}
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
			style={`${placedStyle(props)};--icon-tint:${iconTint(props.node) ?? '#abacb2'};--icon-source:${source() ? `url("${source()}")` : 'none'}`}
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
			style={`${placedStyle(props)}${scrim()}`}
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
				{(child, index) => (
					<PhoenixView
						node={child()}
						path={childPath(props.path ?? '', index)}
						frames={props.frames}
					/>
				)}
			</For>
			<Show when={scrollEnd(props.node, props.path ?? '', props.frames?.())}>
				{(end) => (
					<div
						class='phoenix-scroll-end'
						style={`left:${end()[0]}px;top:${end()[1]}px`}
					/>
				)}
			</Show>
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
	const style = () => placedStyle(props);

	return (
		<Switch fallback={<PhoenixBox node={node()} path={props.path} frames={props.frames} />}>
			<Match when={isHidden(node())}>{null}</Match>
			<Match when={isText(node())}>
				<PhoenixText node={node()} path={props.path} frames={props.frames} />
			</Match>
			<Match when={node().kind === 'lottie'}>
				<LottieView
					src={pictureSource(node())}
					loop={node().props.loop !== false}
					style={style()}
				/>
			</Match>
			<Match when={node().kind === 'rive'}>
				<RiveView props={node().props} style={style()} />
			</Match>
			<Match when={node().kind === 'player' && pictureSource(node())}>
				{(source) => (
					<video
						class='phoenix-player'
						src={source()}
						style={style()}
						autoplay
						loop={node().props.loop !== false}
						playsinline
						muted={node().props.muted !== false}
					/>
				)}
			</Match>
			<Match when={isIcon(node())}>
				<PhoenixIcon node={node()} path={props.path} frames={props.frames} />
			</Match>
			<Match when={isPicture(node()) && pictureSource(node())}>
				{(source) => (
					<img
						class='phoenix-picture'
						style={style()}
						src={source()}
						alt=''
						ref={(element) => rememberNode(element, node())}
					/>
				)}
			</Match>
			<Match when={isPicture(node())}>
				<div class='phoenix-picture phoenix-picture-hidden' style={style()} />
			</Match>
		</Switch>
	);
}

/**
 * Draws a whole node tree laid out by Yoga in the preview engine, as Phoenix lays it out.
 * Until the frames arrive, and if the engine fails, the browser's flexbox lays it out.
 * @param props The root node.
 * @returns The drawn tree.
 */
export function PhoenixScreen(props: PhoenixViewProps) {
	const [host, setHost] = createSignal<HTMLDivElement>();
	const [size, setSize] = createSignal<[number, number]>([0, 0]);
	const [laidOut, setLaidOut] = createSignal<LaidOut>();
	const frames = () => (laidOut()?.tree === props.node ? laidOut()?.frames : undefined);
	let latest = 0;

	createEffect(host, (element) => {
		if (!element) {
			return;
		}

		const observer = new ResizeObserver(() =>
			setSize([element.clientWidth, element.parentElement?.clientHeight ?? 0]),
		);

		observer.observe(element);

		if (element.parentElement) {
			observer.observe(element.parentElement);
		}

		return () => observer.disconnect();
	});

	createEffect(
		() => [host(), props.node, size()] as const,
		([element, tree, [width, height]]) => {
			if (!element || width <= 0) {
				return;
			}

			const request = ++latest;

			phoenixLayout(tree, width, height > 0 ? height : undefined, measureTexts(element, tree))
				.then((laid) => request === latest && setLaidOut({ tree, frames: laid }))
				.catch(() => request === latest && setLaidOut(undefined));
		},
	);

	return (
		<div
			class='phoenix-screen'
			ref={setHost}
			style={frames()?.['']?.[3] ? `height:${frames()?.['']?.[3]}px` : undefined}
		>
			<PhoenixView node={props.node} path='' frames={frames} />
		</div>
	);
}
