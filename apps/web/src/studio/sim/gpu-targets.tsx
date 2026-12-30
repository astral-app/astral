import { For, Match, Show, Switch, createEffect, createMemo, untrack } from 'solid-js';

import type {
	DrawScroller,
	DrawTarget,
	Drawing,
	PhoenixFrame,
	PhoenixNode,
} from '~/studio/engine/preview';

import type { ScreenNode } from '~/studio/engine/phone';

import { LottieView } from './lottie-view';
import { rememberNode } from './drawn-nodes';
import { nodeAt } from './phoenix-path';
import { pictureSource } from './phoenix-style';
import { reachable } from './phone-media';
import { fieldPadding, isField, wraps, type Field } from './field';
import { echoInto } from './typed-echo';
import { RiveView } from './rive-view';
import { saidBy, spokenAttributes, spokenField, type Spoken } from './spoken';
import { SpokenText } from './spoken-text';

/** Where a drawn text field reports that it shows its own text, or leaves it to the canvas again. */
export type EditField = (path: string, editing: boolean) => void;

type GpuTargetsProps = {
	scene: string | undefined;
	tree: PhoenixNode;
	drawing: Drawing;
	scroller: number | null;
	spoken?: Spoken;
	mounted: (path: string, element: HTMLElement) => void;
	scrolled: () => void;
	edit: EditField;
};

type Item =
	| { key: string; order: number; target: DrawTarget }
	| { key: string; order: number; scroller: DrawScroller; index: number };

const SCRIM = { role: 'button', 'aria-label': 'Close' } as const;
const MEDIA_STYLE = 'position:absolute;inset:0;width:100%;height:100%';

function textProp(node: PhoenixNode | undefined, key: string): string | undefined {
	const value = node?.props[key];

	return typeof value === 'string' ? value : undefined;
}

function placed([x, y, width, height]: PhoenixFrame): string {
	return `left:${x}px;top:${y}px;width:${width}px;height:${height}px`;
}

function slopStyle({ slop }: DrawTarget): string {
	const [left, top, right, bottom] = slop.map((edge) => `${-edge}px`);

	return slop.some((edge) => edge > 0) ? `;--slop:${top} ${right} ${bottom} ${left}` : '';
}

function inputStyle(target: DrawTarget, node: PhoenixNode | undefined): string {
	const size = node?.props.fontSize;
	const font = typeof size === 'number' ? `;font-size:${size}px` : '';
	const weight = node?.props.fontWeight;
	const thickness = typeof weight === 'number' ? `;font-weight:${weight}` : '';
	const color = textProp(node, 'color');

	return `${placed(target.frame)}${font}${thickness}${fieldPadding(node, target.frame)}${color ? `;color:${color}` : ''};--placeholder:${textProp(node, 'placeholderColor') ?? 'currentColor'}`;
}

function spacerStyle({ viewport, max }: DrawScroller): string {
	return `position:relative;width:${viewport[2] + max[0]}px;height:${viewport[3] + max[1]}px`;
}

function pageLength({ path, viewport }: DrawScroller, tree: PhoenixNode): number | undefined {
	const props = nodeAt(tree, path)?.props;
	const step = props?.pageStep;

	if (props?.paging !== true) {
		return undefined;
	}

	return typeof step === 'number' && step > 0 ? step : viewport[2];
}

function idAt({ path }: DrawScroller, tree: PhoenixNode): number | undefined {
	return (nodeAt(tree, path) as ScreenNode | undefined)?.id;
}

function isFirm({ path }: DrawScroller, tree: PhoenixNode): boolean {
	return nodeAt(tree, path)?.props.bounces === false;
}

function nameOf({ input, id, path }: DrawTarget): string {
	return input && id ? `field:${id}` : `target:${path}`;
}

function itemsIn(scene: string | undefined, drawing: Drawing, holder: number | null): Item[] {
	const targets = drawing.targets
		.filter((target) => target.scroller === holder)
		.map((target) => ({ key: `${scene}:${nameOf(target)}`, order: target.order, target }));
	const scrollers = drawing.scrollers
		.map((scroller, index) => ({
			key: `${scene}:scroller:${scroller.path}`,
			order: scroller.order,
			scroller,
			index,
		}))
		.filter(({ scroller }) => scroller.parent === holder);

	return [...targets, ...scrollers].sort((left, right) => left.order - right.order);
}

function GpuMedia(props: { node: PhoenixNode; style: string }) {
	return (
		<Switch>
			<Match when={props.node.kind === 'lottie'}>
				<LottieView
					src={reachable(pictureSource(props.node))}
					loop={props.node.props.loop !== false}
					still={props.node.props.animate === false}
					style={props.style}
				/>
			</Match>
			<Match when={props.node.kind === 'rive'}>
				<RiveView props={props.node.props} style={props.style} />
			</Match>
		</Switch>
	);
}

type GpuTargetProps = {
	tree: PhoenixNode;
	target: DrawTarget;
	spoken?: Spoken;
	edit: EditField;
};

function GpuTarget(props: GpuTargetProps) {
	const node = createMemo(() => nodeAt(props.tree, props.target.path));
	const said = createMemo(() => saidBy(props.spoken, node()));
	const readable = () => (node()?.kind === 'text' && !said()?.hidden ? node() : undefined);
	const id = () => props.target.id ?? undefined;
	const value = createMemo(() => textProp(node(), 'value') ?? '');
	let element: Element | undefined;

	function fill(text: string) {
		if (isField(element)) {
			echoInto(element, text);
		}
	}

	function remember(mounted: Element) {
		element = mounted;
		fill(untrack(value));

		const drawn = node();

		if (drawn) {
			rememberNode(mounted, drawn);
		}
	}

	function edit(field: Field, editing: boolean) {
		field.toggleAttribute('data-editing', editing);
		props.edit(props.target.path, editing);
	}

	createEffect(
		() => props.target.path,
		(path, previous) => {
			if (previous !== undefined && element?.hasAttribute('data-editing')) {
				props.edit(previous, false);
				props.edit(path, true);
			}
		},
	);
	createEffect(value, fill);
	createEffect(node, (drawn) => {
		if (element && drawn) {
			rememberNode(element, drawn);
		}
	});

	return (
		<Switch
			fallback={
				<div
					{...(props.target.scrim ? SCRIM : spokenAttributes(said()))}
					class='phoenix-gpu-target'
					style={`${placed(props.target.frame)}${slopStyle(props.target)}`}
					data-reading={props.target.reading ? '' : undefined}
					data-unseen={props.target.unseen ? '' : undefined}
					data-slop={slopStyle(props.target) ? '' : undefined}
					data-phoenix-id={id()}
					data-scrim={props.target.scrim ? '' : undefined}
					data-sheet={props.target.sheet ? JSON.stringify(props.target.sheet) : undefined}
					ref={remember}
				>
					<Show when={said() && readable()}>
						{(shown) => <SpokenText node={shown()} />}
					</Show>
				</div>
			}
		>
			<Match when={props.target.input && wraps(node())}>
				<textarea
					{...spokenField(said())}
					rows={1}
					class='phoenix-input phoenix-gpu-target'
					style={inputStyle(props.target, node())}
					data-phoenix-id={id()}
					ref={remember}
					placeholder={textProp(node(), 'placeholder')}
					onFocus={(event) => edit(event.currentTarget, true)}
					onBlur={({ currentTarget }) =>
						edit(currentTarget, currentTarget.value !== value())
					}
				/>
			</Match>
			<Match when={props.target.input}>
				<input
					{...spokenField(said())}
					class='phoenix-input phoenix-gpu-target'
					style={inputStyle(props.target, node())}
					data-phoenix-id={id()}
					ref={remember}
					placeholder={textProp(node(), 'placeholder')}
					onFocus={(event) => edit(event.currentTarget, true)}
					onBlur={({ currentTarget }) =>
						edit(currentTarget, currentTarget.value !== value())
					}
				/>
			</Match>
			<Match when={props.target.media && node()}>
				{(media) => (
					<div
						{...spokenAttributes(said())}
						class='phoenix-gpu-target phoenix-gpu-media'
						style={placed(props.target.frame)}
						data-phoenix-id={id()}
						ref={remember}
					>
						<GpuMedia node={media()} style={MEDIA_STYLE} />
					</div>
				)}
			</Match>
		</Switch>
	);
}

/**
 * Hit boxes, text fields and animated views (Lottie, Rive) laid over a WebGPU-drawn screen with the same
 * `data-phoenix-id` the DOM view uses, so overlays find presses and typing the same way in both modes.
 * Each scroller is a really scrollable element holding its own targets, so the browser moves them.
 * @param props The drawn tree, core's drawing, which scroller to fill and where to report scrolling.
 * @returns The targets, placed over the canvas.
 */
export function GpuTargets(props: GpuTargetsProps) {
	const items = createMemo(() => itemsIn(props.scene, props.drawing, props.scroller));

	return (
		<For each={items()} keyed={(item) => item.key}>
			{(item) => {
				const target = () => {
					const current = item();

					return 'target' in current ? current.target : undefined;
				};
				const held = () => {
					const current = item();

					return 'scroller' in current ? current : undefined;
				};

				return (
					<>
						<Show when={target()}>
							{(shown) => (
								<GpuTarget
									tree={props.tree}
									target={shown()}
									spoken={props.spoken}
									edit={props.edit}
								/>
							)}
						</Show>
						<Show when={held()}>
							{(shown) => (
								<div
									tabindex={-1}
									class='phoenix-gpu-scroller'
									style={placed(shown().scroller.viewport)}
									data-node={idAt(shown().scroller, props.tree)}
									data-page={pageLength(shown().scroller, props.tree)}
									data-firm={
										isFirm(shown().scroller, props.tree) ? '' : undefined
									}
									ref={(element) => props.mounted(shown().scroller.path, element)}
									onScroll={() => props.scrolled()}
								>
									<div style={spacerStyle(shown().scroller)}>
										<GpuTargets {...props} scroller={shown().index} />
									</div>
								</div>
							)}
						</Show>
					</>
				);
			}}
		</For>
	);
}
