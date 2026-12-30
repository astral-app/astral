import './phoenix.css';
import { textScale, withTextScale } from './text-scale';

import {
	For,
	Match,
	Show,
	Switch,
	createEffect,
	createMemo,
	createSignal,
	flush,
	untrack,
} from 'solid-js';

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
import { reachable } from './phone-media';
import { childPath } from './phoenix-path';
import { frameStyle, measureTexts, scrollEnd } from './phoenix-layout';
import { withKindDefaults } from './phoenix-kind-defaults';
import { keepSame } from './keep-same';
import { rememberNode } from './drawn-nodes';
import { LottieView } from './lottie-view';
import { RiveView } from './rive-view';
import { ShaderView } from './shader-view';
import { wraps, type Field } from './field';
import { echoInto } from './typed-echo';
import { GpuScreen } from './gpu-screen';
import { gpuDrawing } from './gpu-mode';
import {
	pieceAttributes,
	piecesOf,
	saidBy,
	spokenAttributes,
	spokenField,
	type Spoken,
} from './spoken';
import { directionOf, inDirection, screenDirection } from './direction';

export type PhoenixViewProps = {
	node: PhoenixNode;
	path?: string;
	frames?: () => PhoenixFrames | undefined;
	styles?: () => PhoenixStyles | undefined;
	spoken?: () => Spoken | undefined;
};

export type PhoenixScreenProps = {
	node: PhoenixNode;
	fit?: boolean;
	scene?: string;
	painted?: (scene: string | undefined) => void;
	resting?: boolean;
	spoken?: Spoken;
	laidOut?: (tree: PhoenixNode, frames: PhoenixFrames) => void;
};

type LaidOut = { scene: string | undefined; tree: PhoenixNode; frames: PhoenixFrames };

type Styled = { tree: PhoenixNode; styles: PhoenixStyles };

type Unplaced = { scene: string | undefined; tree: PhoenixNode } & Partial<
	Pick<Placed, 'frames' | 'styles'>
>;

type Placed = LaidOut & Pick<Styled, 'styles'>;

type Shown = { built: PhoenixNode; tree: PhoenixNode };

function screenHeight(root: PhoenixFrame | undefined): string | undefined {
	return root?.[3] ? `height:${root[1] + root[3]}px` : undefined;
}

const NEAR_END = 24;
const SCROLLERS = new Set(['list', 'scroll', 'hscroll']);
const EDITABLE_PREFIX = 'astral.input.';

function placedStyle(props: PhoenixViewProps): string {
	const path = props.path ?? '';

	return `${props.styles?.()?.[path] ?? ''}${frameStyle(props.frames?.()?.[path])}`;
}

function createDrawn(props: PhoenixViewProps) {
	const [element, setElement] = createSignal<Element>();

	createEffect(
		() => [element(), props.node] as const,
		([drawn, node]) => {
			if (drawn) {
				rememberNode(drawn, node);
			}
		},
	);

	return (drawn: Element) => {
		rememberNode(
			drawn,
			untrack(() => props.node),
		);
		setElement(drawn);
	};
}

function saidIn(props: PhoenixViewProps) {
	return saidBy(props.spoken?.(), props.node);
}

function boxAttributes(props: PhoenixViewProps) {
	const attributes = spokenAttributes(saidIn(props));

	return SCROLLERS.has(props.node.kind) ? { ...attributes, tabindex: '-1' } : attributes;
}

function linkIn(props: PhoenixViewProps, index: number) {
	return saidIn(props) && !saidIn(props)?.hidden
		? pieceAttributes(piecesOf(props.node)[index])
		: {};
}

function stickToEnd(element: HTMLElement): () => void {
	let atEnd = true;

	function pin() {
		if (atEnd) {
			element.scrollTop = element.scrollHeight;
		}
	}

	function moved() {
		atEnd = element.scrollHeight - element.clientHeight - element.scrollTop < NEAR_END;
	}

	const observer = new ResizeObserver(pin);

	for (const child of element.children) {
		observer.observe(child);
	}

	observer.observe(element);
	element.addEventListener('scroll', moved, { passive: true });
	pin();

	return () => {
		element.removeEventListener('scroll', moved);
		observer.disconnect();
	};
}

function PhoenixText(props: PhoenixViewProps) {
	const drawn = createDrawn(props);

	return (
		<span
			{...spokenAttributes(saidIn(props))}
			class='phoenix-text'
			style={placedStyle(props)}
			ref={drawn}
		>
			<For each={spans(props.node)} keyed={false}>
				{(span, index) => (
					<Show
						when={reachable(span().image ?? '')}
						fallback={
							<span
								{...linkIn(props, index)}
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

function isEditable({ node, spoken }: PhoenixViewProps): boolean {
	return (
		node.kind === 'input' &&
		(spoken?.() !== undefined ||
			(typeof node.props.accessibilityId === 'string' &&
				node.props.accessibilityId.startsWith(EDITABLE_PREFIX)))
	);
}

function PhoenixInput(props: PhoenixViewProps) {
	const text = (key: string) =>
		typeof props.node.props[key] === 'string' ? (props.node.props[key] as string) : '';
	const value = createMemo(() => text('value'));
	const style = () =>
		`${placedStyle(props)};--placeholder:${text('placeholderColor') || 'currentColor'}`;
	const drawn = createDrawn(props);
	let element: Field | undefined;

	function remember(mounted: Field) {
		element = mounted;
		echoInto(mounted, untrack(value));
		drawn(mounted);
	}

	createEffect(value, (typed) => element && echoInto(element, typed));

	return (
		<Show
			when={wraps(props.node)}
			fallback={
				<input
					{...spokenField(saidIn(props))}
					class='phoenix-input'
					style={style()}
					data-phoenix-id={text('accessibilityId')}
					placeholder={text('placeholder')}
					ref={remember}
				/>
			}
		>
			<textarea
				{...spokenField(saidIn(props))}
				rows={1}
				class='phoenix-input'
				style={style()}
				data-phoenix-id={text('accessibilityId')}
				placeholder={text('placeholder')}
				ref={remember}
			/>
		</Show>
	);
}

function PhoenixIcon(props: PhoenixViewProps) {
	const source = () => pictureSource(props.node);
	const drawn = createDrawn(props);

	return (
		<div
			{...spokenAttributes(saidIn(props))}
			class={['phoenix-icon', { 'phoenix-icon-missing': !source() }]}
			ref={drawn}
			style={`${placedStyle(props)};--icon-tint:${iconTint(props.node) ?? '#abacb2'};--icon-source:${source() ? `url("${source()}")` : 'none'}`}
		/>
	);
}

function PhoenixBox(props: PhoenixViewProps) {
	const [element, setElement] = createSignal<HTMLDivElement>();
	const drawn = createDrawn(props);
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
			{...boxAttributes(props)}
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
				drawn(target);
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
						spoken={props.spoken}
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
	const drawn = createDrawn(props);

	return (
		<Switch
			fallback={
				<PhoenixBox
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
					spoken={props.spoken}
				/>
			}
		>
			<Match when={isHidden(node())}>{null}</Match>
			<Match when={isEditable(props)}>
				<PhoenixInput
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
					spoken={props.spoken}
				/>
			</Match>
			<Match when={isText(node())}>
				<PhoenixText
					node={node()}
					path={props.path}
					frames={props.frames}
					styles={props.styles}
					spoken={props.spoken}
				/>
			</Match>
			<Match when={node().kind === 'lottie'}>
				<LottieView
					src={reachable(pictureSource(node()))}
					loop={node().props.loop !== false}
					still={node().props.animate === false}
					style={style()}
				/>
			</Match>
			<Match when={node().kind === 'rive'}>
				<RiveView props={node().props} style={style()} />
			</Match>
			<Match when={node().kind === 'shader'}>
				<ShaderView node={node()} style={style()} />
			</Match>
			<Match when={node().kind === 'player' && reachable(pictureSource(node()))}>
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
					spoken={props.spoken}
				/>
			</Match>
			<Match when={isPicture(node()) && reachable(pictureSource(node()))}>
				{(source) => (
					<img
						{...spokenAttributes(saidIn(props))}
						class='phoenix-picture'
						style={style()}
						src={source()}
						alt=''
						ref={drawn}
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

	const placed = createMemo((before: Placed | undefined) => {
		const [shown, laid, computed] = [tree(), frames(), styles()];

		if (!shown || !laid || !computed) {
			return before;
		}

		const scene = laidOut()?.scene;
		const last = before?.scene === scene ? before : undefined;

		return {
			scene,
			tree: keepSame(last?.tree, shown),
			frames: keepSame(last?.frames, laid),
			styles: keepSame(last?.styles, computed),
		};
	});
	const spoken = createMemo((before: Spoken | undefined) =>
		props.spoken ? keepSame(before, props.spoken) : undefined,
	);
	const drawings = (): Unplaced[] => {
		const unplaced = failed() ? built() : tree();
		const latest = failed() ? undefined : placed();

		return latest ? [latest] : unplaced ? [{ scene: props.scene, tree: unplaced }] : [];
	};

	const drawnByPage = () => (
		<For each={drawings()} keyed={(drawing: Unplaced) => drawing.scene}>
			{(drawing) => (
				<PhoenixView
					node={drawing().tree}
					path=''
					frames={() => drawing().frames}
					styles={() => drawing().styles}
					spoken={spoken}
				/>
			)}
		</For>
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
							spoken={props.spoken}
						/>
					)}
				</Show>
			</Show>
		</div>
	);
}
