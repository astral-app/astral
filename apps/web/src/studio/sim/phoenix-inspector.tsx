import type { JSX } from '@solidjs/web';
import { Portal } from '@solidjs/web';
import { phoneBody, phoneWindow } from './phone-window';
import { For, Show, createEffect, createSignal } from 'solid-js';

import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixNode } from '~/studio/engine/preview';

import type { Why, WhyStep } from '~/studio/why';

import { selectorCalls } from '~/studio/engine/tools';

import { elementName, type PickedElement } from '~/studio/elements/element-picks';

import type { PickedColour } from './colour-pick';
import { outlinedNodes } from './outlined-nodes';
import { flashedNodes } from './perf-hud';
import { hookHints } from './hook-hints';
import { nodeOf } from './drawn-nodes';
import { pickingObject, setPickedNodes, setPickingObject } from '~/studio/objects/object-picks';
import { inspecting, restyling, setRestyling } from './inspecting';
import { TrailPanel, type TrailTools } from './trail-panel';
import { WhyPanel } from './why-panel';
import { textOf } from './clicked-word';
import { clickedWord } from './text-links';
import type { ShownWord } from '~/studio/word-trail';

type Picked = {
	frame: DOMRect;
	x: number;
	y: number;
	/** None while picking an element to restyle. */
	colours: PickedColour[] | undefined;
	elements: PickedElement[];
};
type ColoursProps = {
	colours: PickedColour[];
	onToken: (token: string) => void;
	onClose: () => void;
};
type ColourPicksProps = {
	picked: Picked;
	onToken: (token: string) => void;
	onElement: (element: PickedElement) => void;
	onPoint: (element: PickedElement) => void;
	onClose: () => void;
};

type Inspected = {
	node: PhoenixNode;
	target: string | undefined;
	frame: DOMRect;
	x: number;
	y: number;
	steps: WhyStep[] | null;
	/** The text of the node, and the word under the pointer. */
	words?: { text: string; word: ShownWord | undefined };
};

const MAX_PROPS_TEXT = 900;
const INSPECTOR_WIDTH = 320;
const INSPECTOR_HEIGHT = 460;
const ELEMENTS_HEIGHT = 170;
const PICKS_GAP = 12;
const OUTLINE_REFRESH_MS = 400;

function accessibilityId(node: PhoenixNode): string | undefined {
	return typeof node.props.accessibilityId === 'string' ? node.props.accessibilityId : undefined;
}

function nearestTarget(element: Element): string | undefined {
	for (let current: Element | null = element; current; current = current.parentElement) {
		const node = nodeOf(current);
		const id = node && accessibilityId(node);

		if (id) {
			return id;
		}
	}

	return undefined;
}

function CopyCall(props: { label: string; code: string }) {
	const [copied, setCopied] = createSignal(false);

	function copy() {
		void navigator.clipboard.writeText(props.code).then(() => setCopied(true));
	}

	return (
		<div class='phoenix-hook-hint'>
			<button type='button' onClick={copy}>
				{copied() ? 'Copied' : `Copy ${props.label}`}
			</button>
			<pre>{props.code}</pre>
		</div>
	);
}

function propsText(node: PhoenixNode): string {
	const text = JSON.stringify(node.props, null, 1);

	return text.length > MAX_PROPS_TEXT ? `${text.slice(0, MAX_PROPS_TEXT)}…` : text;
}

/**
 * Finds what is drawn at a point of the window.
 * @param shown The window's document.
 * @param x The point from the left.
 * @param y The point from the top.
 * @returns The topmost element that draws a node there.
 */
export function seenAt(shown: Document, x: number, y: number): Element | undefined {
	return shown
		.elementsFromPoint(x, y)
		.find((hit) => nodeOf(hit) && !hit.hasAttribute('data-unseen'));
}

function nodesAt(shown: Document, x: number, y: number): number[] {
	return shown
		.elementsFromPoint(x, y)
		.map((hit) => (nodeOf(hit) as ScreenNode | undefined)?.id)
		.filter((id) => id !== undefined);
}

function describe(element: Element, x: number, y: number): Inspected | null {
	const node = nodeOf(element);

	return node
		? {
				node,
				target: nearestTarget(element),
				frame: element.getBoundingClientRect(),
				x,
				y,
				steps: null,
			}
		: null;
}

/**
 * Finds the element that draws a node.
 * @param root Where to look.
 * @param id The node's id.
 * @returns The element, or undefined when the node is not on screen.
 */
export function elementOf(root: Element, id: number): HTMLElement | undefined {
	return [...root.querySelectorAll<HTMLElement>('*')].find(
		(element) => (nodeOf(element) as ScreenNode | undefined)?.id === id,
	);
}

function shownPart(frame: DOMRect, screen: DOMRect): DOMRect | undefined {
	const left = Math.max(frame.left, screen.left);
	const top = Math.max(frame.top, screen.top);
	const width = Math.min(frame.right, screen.right) - left;
	const height = Math.min(frame.bottom, screen.bottom) - top;

	return width > 0 && height > 0 ? new DOMRect(left, top, width, height) : undefined;
}

/**
 * Measures where nodes are drawn.
 * @param root Where to look.
 * @param nodes The nodes' ids.
 * @returns A window rectangle for the visible part of each node on screen.
 */
export function outlinedFrames(root: Element | undefined, nodes: ReadonlySet<number>): DOMRect[] {
	if (!root || nodes.size === 0) {
		return [];
	}

	const screen = (root.querySelector('.phoenix-screen') ?? root).getBoundingClientRect();

	return [...root.querySelectorAll('*')]
		.filter((element) => {
			const id = (nodeOf(element) as ScreenNode | undefined)?.id;
			return id !== undefined && nodes.has(id);
		})
		.map((element) => shownPart(element.getBoundingClientRect(), screen))
		.filter((frame) => frame !== undefined);
}

function swatch(argb: string): string {
	return `#${argb.slice(2)}${argb.slice(0, 2)}`;
}

function picksTop({ y, colours }: Picked): number {
	const height = colours ? INSPECTOR_HEIGHT : ELEMENTS_HEIGHT;

	if (!colours && y + PICKS_GAP + height > phoneWindow().innerHeight) {
		return Math.max(8, y - PICKS_GAP - height);
	}

	return Math.max(8, Math.min(y + PICKS_GAP, phoneWindow().innerHeight - height));
}

function Colours(props: ColoursProps) {
	return (
		<>
			<b>Colours here</b>
			<Show when={props.colours.length === 0}>
				<div>This element draws no colour of its own.</div>
			</Show>
			<For each={props.colours}>
				{(colour) => (
					<div class='phoenix-colour-row'>
						<span
							class='phoenix-colour-swatch'
							style={{ background: swatch(colour.argb) }}
						/>
						<span>
							{colour.prop} <code>{colour.argb}</code>
						</span>
						<div class='phoenix-colour-tokens'>
							<Show
								when={colour.tokens.length > 0}
								fallback={<span>No Discord token has this colour.</span>}
							>
								<Show when={colour.closest}>
									<span>Closest:</span>
								</Show>
								<For each={colour.tokens}>
									{(token) => (
										<button
											type='button'
											onClick={() => {
												props.onToken(token);
												props.onClose();
											}}
										>
											{token}
										</button>
									)}
								</For>
							</Show>
						</div>
					</div>
				)}
			</For>
		</>
	);
}

function ColourPicks(props: ColourPicksProps) {
	return (
		<div
			class='phoenix-inspector phoenix-colour-pick pinned'
			style={{
				left: `${Math.min(props.picked.x + 12, phoneWindow().innerWidth - INSPECTOR_WIDTH - 8)}px`,
				top: `${picksTop(props.picked)}px`,
			}}
			role='dialog'
			aria-label={props.picked.colours ? 'Colours here' : 'Elements here'}
		>
			<Show when={!props.picked.colours && props.picked.elements.length === 0}>
				<div>Discord gives nothing here a name to restyle it by.</div>
			</Show>
			<Show when={props.picked.elements.length > 0}>
				<b>Change only this</b>
				<div class='phoenix-colour-tokens'>
					<For each={props.picked.elements}>
						{(element) => (
							<button
								type='button'
								title={element.id}
								onPointerEnter={() => props.onPoint(element)}
								onFocus={() => props.onPoint(element)}
								onClick={() => {
									props.onElement(element);
									props.onClose();
								}}
							>
								{elementName(element.id)}
							</button>
						)}
					</For>
				</div>
			</Show>
			<Show when={props.picked.colours}>
				{(colours) => (
					<Colours colours={colours()} onToken={props.onToken} onClose={props.onClose} />
				)}
			</Show>
		</div>
	);
}

/**
 * Places an outline over a window rectangle.
 * @param frame The rectangle.
 * @returns The style.
 */
export function outline(frame: DOMRect) {
	return {
		left: `${frame.left}px`,
		top: `${frame.top}px`,
		width: `${frame.width}px`,
		height: `${frame.height}px`,
	};
}

/**
 * Wraps a drawn Phoenix tree: Alt-hover or inspecting shows a node's props, target and hooks, a click says what changed it,
 * and a right-click, or a tap while picking, lists the elements to restyle and the colours with their Discord tokens.
 * @param props The drawn tree, and how to ask the phone about a node.
 * @returns The tree with the inspector.
 */
export function PhoenixInspector(props: {
	children: JSX.Element;
	why: (node: number) => Promise<Why>;
	trail?: TrailTools;
	colours?: (node: PhoenixNode) => PickedColour[];
	onToken?: (token: string) => void;
	elements?: (node: PhoenixNode) => PickedElement[];
	onElement?: (element: PickedElement) => void;
}) {
	const [inspected, setInspected] = createSignal<Inspected | null>(null);
	const [picked, setPicked] = createSignal<Picked | null>(null);
	const [failing, setFailing] = createSignal<DOMRect[]>([]);
	const [flashed, setFlashed] = createSignal<DOMRect[]>([]);
	let root: HTMLDivElement | undefined;

	createEffect(outlinedNodes, (nodes) => {
		const refresh = () => setFailing(outlinedFrames(root, nodes));
		refresh();

		if (nodes.size === 0) {
			return;
		}

		const timer = setInterval(refresh, OUTLINE_REFRESH_MS);

		return () => clearInterval(timer);
	});
	createEffect(flashedNodes, (nodes) => {
		setFlashed(outlinedFrames(root, nodes));
	});
	const pinned = () => inspected()?.steps !== null && inspected() !== null;

	function inspect(event: PointerEvent) {
		if (pinned() && inspecting()) {
			return;
		}

		const element =
			event.altKey || inspecting()
				? seenAt(phoneWindow().document, event.clientX, event.clientY)
				: undefined;

		setInspected(element ? describe(element, event.clientX, event.clientY) : null);
	}

	function swallow(event: Event) {
		if (inspecting() || restyling() || pickingObject()) {
			event.preventDefault();
			event.stopPropagation();
		}
	}

	function openData(event: MouseEvent) {
		const nodes = nodesAt(phoneWindow().document, event.clientX, event.clientY);

		if (nodes.length > 0) {
			setPickedNodes(nodes);
			setPickingObject(false);
		}
	}

	function explain(event: MouseEvent) {
		if (pickingObject()) {
			swallow(event);
			openData(event);
			return;
		}

		if (restyling()) {
			event.stopPropagation();
			pick(event);
			return;
		}

		if (!inspecting()) {
			return;
		}

		swallow(event);

		const element = seenAt(phoneWindow().document, event.clientX, event.clientY);
		const found = element && describe(element, event.clientX, event.clientY);
		const id = (found?.node as ScreenNode | undefined)?.id;

		if (!found || id === undefined) {
			setInspected(null);
			return;
		}

		const text = textOf(found.node);
		const point = { x: event.clientX, y: event.clientY };
		const word = text ? clickedWord(element, text, point) : undefined;

		void Promise.all([props.why(id), word]).then(([{ target, steps }, clicked]) =>
			setInspected({
				...found,
				target: target ?? undefined,
				steps,
				words: text ? { text, word: clicked } : undefined,
			}),
		);
	}

	function pick(event: MouseEvent) {
		const colours = props.colours;
		const element = colours && seenAt(phoneWindow().document, event.clientX, event.clientY);
		const node = element && nodeOf(element);

		if (!colours || !element || !node) {
			return;
		}

		event.preventDefault();
		setPicked({
			frame: element.getBoundingClientRect(),
			x: event.clientX,
			y: event.clientY,
			colours: restyling() ? undefined : colours(node),
			elements: props.elements?.(node) ?? [],
		});
	}

	function point({ node }: PickedElement) {
		const element = root && elementOf(root, node);
		const current = picked();

		if (element && current) {
			setPicked({ ...current, frame: element.getBoundingClientRect() });
		}
	}

	function dismissPick(event: Event) {
		if ('key' in event && event.key !== 'Escape') {
			return;
		}

		if (event.target instanceof Element && event.target.closest('.phoenix-colour-pick')) {
			return;
		}

		setPicked(null);
	}

	createEffect(picked, (shown) => {
		if (!shown) {
			return;
		}

		const target = phoneWindow();

		target.addEventListener('pointerdown', dismissPick, { capture: true });
		target.addEventListener('keydown', dismissPick);

		return () => {
			target.removeEventListener('pointerdown', dismissPick, { capture: true });
			target.removeEventListener('keydown', dismissPick);
		};
	});

	function leave() {
		if (!pinned()) {
			setInspected(null);
		}
	}

	createEffect(inspecting, () => {
		setInspected(null);
	});

	function listen(element: HTMLDivElement) {
		root = element;

		for (const kind of ['pointerdown', 'pointerup', 'touchstart'])
			element.addEventListener(kind, swallow, { capture: true });

		element.addEventListener('click', explain, { capture: true });
	}

	return (
		<div
			class={[
				'phoenix-inspected',
				{ inspecting: inspecting() || restyling() || pickingObject() },
			]}
			onPointerMove={inspect}
			onPointerLeave={leave}
			onContextMenu={pick}
			ref={listen}
		>
			{props.children}
			<Show when={picked()}>
				{(shown) => (
					<Portal mount={phoneBody()}>
						<div class='phoenix-outline picked' style={outline(shown().frame)} />
						<ColourPicks
							picked={shown()}
							onToken={(token) => props.onToken?.(token)}
							onElement={(element) => {
								setRestyling(false);
								props.onElement?.(element);
							}}
							onPoint={point}
							onClose={() => setPicked(null)}
						/>
					</Portal>
				)}
			</Show>
			<Portal mount={phoneBody()}>
				<For each={failing()}>
					{(frame) => (
						<div class='phoenix-outline found-outline' style={outline(frame)} />
					)}
				</For>
				<For each={flashed()}>
					{(frame) => <div class='phoenix-outline update-flash' style={outline(frame)} />}
				</For>
			</Portal>
			<Show when={inspected()}>
				{(shown) => (
					<Portal mount={phoneBody()}>
						<Show when={inspecting()}>
							<div class='phoenix-outline' style={outline(shown().frame)} />
						</Show>
						<div
							class={['phoenix-inspector', { pinned: pinned() }]}
							style={{
								left: `${Math.min(shown().x + 12, phoneWindow().innerWidth - INSPECTOR_WIDTH - 8)}px`,
								top: `${Math.max(8, Math.min(shown().y + 12, phoneWindow().innerHeight - INSPECTOR_HEIGHT))}px`,
							}}
							role='tooltip'
						>
							<b>{shown().node.kind}</b>
							<Show when={accessibilityId(shown().node)}>
								{(id) => <div>id {id()}</div>}
							</Show>
							<Show when={shown().steps}>
								{(steps) => <WhyPanel steps={steps()} />}
							</Show>
							<Show when={props.trail}>
								{(tools) => (
									<Show when={shown().words}>
										{(words) => (
											<TrailPanel
												node={(shown().node as ScreenNode).id}
												text={words().text}
												word={words().word}
												tools={tools()}
											/>
										)}
									</Show>
								)}
							</Show>
							<div>insert target {shown().target ?? 'none above this node'}</div>
							<Show when={shown().target}>
								{(target) => {
									const calls = selectorCalls(target(), shown().node.kind);

									return (
										<>
											<CopyCall label='ui.patch' code={calls.patch} />
											<CopyCall label='ui.insert' code={calls.insert} />
										</>
									);
								}}
							</Show>
							<For each={hookHints(shown().node.kind, shown().target)}>
								{(hint) => (
									<div class='phoenix-hook-hint'>
										<code>{hint.api}</code>
										<pre>{hint.snippet}</pre>
									</div>
								)}
							</For>
							<pre>{propsText(shown().node)}</pre>
						</div>
					</Portal>
				)}
			</Show>
		</div>
	);
}
