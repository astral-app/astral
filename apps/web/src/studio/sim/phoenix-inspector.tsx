import type { JSX } from '@solidjs/web';
import { Portal } from '@solidjs/web';
import { For, Show, createEffect, createSignal } from 'solid-js';

import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixNode } from '~/studio/engine/preview';

import type { Why, WhyStep } from '~/studio/why';

import { selectorCalls } from '~/studio/engine/tools';

import { contrastNodes } from './contrast-outlines';
import { flashedNodes } from './perf-hud';
import { hookHints } from './hook-hints';
import { inspecting } from './inspecting';
import { WhyPanel } from './why-panel';

type Inspected = {
	node: PhoenixNode;
	target: string | undefined;
	frame: DOMRect;
	x: number;
	y: number;
	steps: WhyStep[] | null;
};

const drawn = new WeakMap<Element, PhoenixNode>();
const MAX_PROPS_TEXT = 900;
const INSPECTOR_WIDTH = 320;
const INSPECTOR_HEIGHT = 460;
const OUTLINE_REFRESH_MS = 400;

/**
 * Remembers which Phoenix node an element draws, for the inspector.
 * @param element The drawn element.
 * @param node The node.
 */
export function rememberNode(element: Element, node: PhoenixNode) {
	drawn.set(element, node);
}

/**
 * Finds the Phoenix node an element draws.
 * @param element The element.
 * @returns The node, or undefined when the element draws none.
 */
export function nodeOf(element: Element): PhoenixNode | undefined {
	return drawn.get(element);
}

function accessibilityId(node: PhoenixNode): string | undefined {
	return typeof node.props.accessibilityId === 'string' ? node.props.accessibilityId : undefined;
}

function nearestTarget(element: Element): string | undefined {
	for (let current: Element | null = element; current; current = current.parentElement) {
		const node = drawn.get(current);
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

function seenAt(x: number, y: number): Element | undefined {
	return document.elementsFromPoint(x, y).find((hit) => drawn.has(hit));
}

function describe(element: Element, x: number, y: number): Inspected | null {
	const node = drawn.get(element);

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

function outlinedFrames(root: Element | undefined, nodes: ReadonlySet<number>): DOMRect[] {
	if (!root || nodes.size === 0) {
		return [];
	}

	return [...root.querySelectorAll('*')]
		.filter((element) => {
			const id = (drawn.get(element) as ScreenNode | undefined)?.id;
			return id !== undefined && nodes.has(id);
		})
		.map((element) => element.getBoundingClientRect());
}

function outline(frame: DOMRect) {
	return {
		left: `${frame.left}px`,
		top: `${frame.top}px`,
		width: `${frame.width}px`,
		height: `${frame.height}px`,
	};
}

/**
 * Wraps a drawn Phoenix tree: holding Alt while hovering, or turning on inspecting, shows the node under the pointer,
 * its properties and the accessibility id a plugin's insert or patch would target there, with the hooks that reach it.
 * A click while inspecting presses nothing and says which addon changed what is there, from what to what.
 * @param props The drawn tree, and how to ask the phone about a node.
 * @returns The tree with the inspector.
 */
export function PhoenixInspector(props: {
	children: JSX.Element;
	why: (node: number) => Promise<Why>;
}) {
	const [inspected, setInspected] = createSignal<Inspected | null>(null);
	const [failing, setFailing] = createSignal<DOMRect[]>([]);
	const [flashed, setFlashed] = createSignal<DOMRect[]>([]);
	let root: HTMLDivElement | undefined;

	createEffect(contrastNodes, (nodes) => {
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
			event.altKey || inspecting() ? seenAt(event.clientX, event.clientY) : undefined;

		setInspected(element ? describe(element, event.clientX, event.clientY) : null);
	}

	function swallow(event: Event) {
		if (inspecting()) {
			event.preventDefault();
			event.stopPropagation();
		}
	}

	function explain(event: MouseEvent) {
		if (!inspecting()) {
			return;
		}

		swallow(event);

		const element = seenAt(event.clientX, event.clientY);
		const found = element && describe(element, event.clientX, event.clientY);
		const id = (found?.node as ScreenNode | undefined)?.id;

		if (!found || id === undefined) {
			setInspected(null);
			return;
		}

		void props
			.why(id)
			.then(({ target, steps }) =>
				setInspected({ ...found, target: target ?? undefined, steps }),
			);
	}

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
			class={['phoenix-inspected', { inspecting: inspecting() }]}
			onPointerMove={inspect}
			onPointerLeave={leave}
			ref={listen}
		>
			{props.children}
			<Portal>
				<For each={failing()}>
					{(frame) => (
						<div class='phoenix-outline contrast-failure' style={outline(frame)} />
					)}
				</For>
				<For each={flashed()}>
					{(frame) => <div class='phoenix-outline update-flash' style={outline(frame)} />}
				</For>
			</Portal>
			<Show when={inspected()}>
				{(shown) => (
					<Portal>
						<Show when={inspecting()}>
							<div class='phoenix-outline' style={outline(shown().frame)} />
						</Show>
						<div
							class={['phoenix-inspector', { pinned: pinned() }]}
							style={{
								left: `${Math.min(shown().x + 12, innerWidth - INSPECTOR_WIDTH - 8)}px`,
								top: `${Math.max(8, Math.min(shown().y + 12, innerHeight - INSPECTOR_HEIGHT))}px`,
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
