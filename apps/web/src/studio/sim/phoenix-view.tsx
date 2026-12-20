import './phoenix.css';
import { textScale, withTextScale } from './text-scale';

import { For, Match, Show, Switch, createEffect, createMemo, createSignal, flush } from 'solid-js';

import {
	type PhoenixFrame,
	type PhoenixFrames,
	type PhoenixNode,
	type PhoenixStyles,
	phoenixLayout,
	phoenixShown,
	phoenixStyles,
} from '~/studio/engine/preview';

import {
	iconTint,
	isHidden,
	isIcon,
	isPicture,
	isText,
	pictureSource,
	spans,
} from './phoenix-style';
import { childPath, frameStyle, measureTexts, scrollEnd } from './phoenix-layout';
import { withKindDefaults } from './phoenix-kind-defaults';
import { rememberNode } from './phoenix-inspector';
import { LottieView } from './lottie-view';
import { RiveView } from './rive-view';
import { GpuScreen } from './gpu-screen';
import { gpuDrawing } from './gpu-mode';
import { directionOf, inDirection, screenDirection } from './direction';

export type PhoenixViewProps = {
	node: PhoenixNode;
	path?: string;
	frames?: () => PhoenixFrames | undefined;
	styles?: () => PhoenixStyles | undefined;
};

export type PhoenixScreenProps = {
	node: PhoenixNode;
	fit?: boolean;
	scene?: string;
	painted?: (scene: string | undefined) => void;
	resting?: boolean;
	laidOut?: (tree: PhoenixNode, frames: PhoenixFrames) => void;
};

type LaidOut = { scene: string | undefined; tree: PhoenixNode; frames: PhoenixFrames };

type Styled = { tree: PhoenixNode; styles: PhoenixStyles };

type Shown = { built: PhoenixNode; tree: PhoenixNode };

function screenHeight(root: PhoenixFrame | undefined): string | undefined {
	return root?.[3] ? `height:${root[1] + root[3]}px` : undefined;
}

const EDITABLE_PREFIX = 'astral.input.';

function placedStyle(props: PhoenixViewProps): string {
	const path = props.path ?? '';

	return `${props.styles?.()?.[path] ?? ''}${frameStyle(props.frames?.()?.[path])}`;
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

function isEditable(node: PhoenixNode): boolean {
	return (
		node.kind === 'input' &&
		typeof node.props.accessibilityId === 'string' &&
		node.props.accessibilityId.startsWith(EDITABLE_PREFIX)
	);
}

function PhoenixInput(props: PhoenixViewProps) {
	const text = (key: string) =>
		typeof props.node.props[key] === 'string' ? (props.node.props[key] as string) : '';

	return (
		<input
			class='phoenix-input'
			style={`${placedStyle(props)};--placeholder:${text('placeholderColor') || 'currentColor'}`}
			data-phoenix-id={text('accessibilityId')}
			value={text('value')}
			placeholder={text('placeholder')}
			ref={(element) => rememberNode(element, props.node)}
		/>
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
			<For each={props.node.children} keyed={false}>
				{(child, index) => (
					<PhoenixView
						node={child()}
						path={childPath(props.path ?? '', index)}
						frames={props.frames}
						styles={props.styles}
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
		<Switch
			fallback={
				<PhoenixBox
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
				/>
			}
		>
			<Match when={isHidden(node())}>{null}</Match>
			<Match when={isEditable(node())}>
				<PhoenixInput
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
				/>
			</Match>
			<Match when={isText(node())}>
				<PhoenixText
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
				/>
			</Match>
			<Match when={node().kind === 'lottie'}>
				<LottieView
					src={pictureSource(node())}
					loop={node().props.loop !== false}
					still={node().props.animate === false}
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
				<PhoenixIcon
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
				/>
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
 * What was drawn before stays until the new tree is laid out. If the engine fails, the browser's flexbox lays it out.
 * A new tree of the same scene keeps scroll positions and typed text.
 * @param props The root node, the name of the scene it shows and what to tell once it is painted.
 * @returns The drawn tree.
 */
export function PhoenixScreen(props: PhoenixScreenProps) {
	const [host, setHost] = createSignal<HTMLDivElement>();
	const [size, setSize] = createSignal<[number, number]>([0, 0]);
	const [laidOut, setLaidOut] = createSignal<LaidOut>();
	const built = createMemo(() => withTextScale(withKindDefaults(props.node), textScale()));
	const [shownTree, setShownTree] = createSignal<Shown>();
	const [failed, setFailed] = createSignal(false);
	const tree = () => {
		const shown = shownTree();

		return shown?.built === built() ? shown.tree : undefined;
	};
	const frames = () => (laidOut()?.tree === tree() ? laidOut()?.frames : undefined);
	const [styled, setStyled] = createSignal<Styled>();
	const styles = () => (styled()?.tree === tree() ? styled()?.styles : undefined);
	let latest = 0;

	createEffect(built, (source) => {
		phoenixShown(source)
			.then((shown) => {
				if (source === built()) {
					setShownTree({ built: source, tree: shown });
				}
			})
			.catch(() => setFailed(true));
	});

	createEffect(tree, (shown) => {
		if (!shown) {
			return;
		}

		phoenixStyles(shown)
			.then((computed) => {
				if (shown === tree()) {
					setStyled({ tree: shown, styles: computed });
				}
			})
			.catch(() => setFailed(true));
	});

	createEffect(host, (element) => {
		if (!element) {
			return;
		}

		const observer = new ResizeObserver(() =>
			setSize([element.clientWidth, element.parentElement?.clientHeight ?? 0]),
		);

		setSize([element.clientWidth, element.parentElement?.clientHeight ?? 0]);
		observer.observe(element);

		if (element.parentElement) {
			observer.observe(element.parentElement);
		}

		return () => observer.disconnect();
	});

	createEffect(
		() => [host(), tree(), size(), props.scene, screenDirection()] as const,
		([element, tree, [width, height], scene]) => {
			if (!element || !tree || width <= 0) {
				return;
			}

			const direction = directionOf(element);

			const request = ++latest;

			inDirection(direction, () => measureTexts(tree))
				.then((texts) =>
					inDirection(direction, () =>
						phoenixLayout(
							tree,
							width,
							height > 0 && !props.fit ? height : undefined,
							texts,
							direction === 'rtl',
						),
					),
				)
				.then((laid) => {
					if (request === latest) {
						setLaidOut({ scene, tree, frames: laid });
						props.laidOut?.(tree, laid);
						flush();
					}
				})
				.catch(() => request === latest && setFailed(true));
		},
	);

	createEffect(
		() =>
			[
				failed() || (!gpuDrawing() && Boolean(frames()) && Boolean(styles())),
				props.scene,
			] as const,
		([shown, scene]) => {
			if (shown) {
				props.painted?.(scene);
			}
		},
	);

	const drawnByPage = () => (
		<Show when={tree() ?? (failed() ? built() : undefined)}>
			{(shown) => <PhoenixView node={shown()} path='' frames={frames} styles={styles} />}
		</Show>
	);

	return (
		<div class='phoenix-screen' ref={setHost} style={screenHeight(frames()?.[''])}>
			<Show when={gpuDrawing() && !failed()} fallback={drawnByPage()}>
				<Show when={laidOut()}>
					{(laid) => (
						<GpuScreen
							scene={laid().scene}
							tree={laid().tree}
							frames={laid().frames}
							fallback={drawnByPage()}
							painted={props.painted}
							resting={props.resting}
						/>
					)}
				</Show>
			</Show>
		</div>
	);
}
