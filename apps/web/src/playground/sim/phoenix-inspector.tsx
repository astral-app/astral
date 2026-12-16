import type { JSX } from '@solidjs/web';
import { Portal } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';

import type { PhoenixNode } from '~/playground/engine/preview';

import { hookHints } from './hook-hints';

type Inspected = { node: PhoenixNode; target: string | undefined; x: number; y: number };

const drawn = new WeakMap<Element, PhoenixNode>();
const MAX_PROPS_TEXT = 900;
const INSPECTOR_WIDTH = 300;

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

function nodeAt(element: Element | null): Element | undefined {
	for (let current = element; current; current = current.parentElement)
		if (drawn.has(current)) {
			return current;
		}

	return undefined;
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

function propsText(node: PhoenixNode): string {
	const text = JSON.stringify(node.props, null, 1);

	return text.length > MAX_PROPS_TEXT ? `${text.slice(0, MAX_PROPS_TEXT)}…` : text;
}

/**
 * Wraps a drawn Phoenix tree: holding Alt while hovering shows the node under the pointer, its properties and the
 * accessibility id a plugin's insert or patch would target there, with the hooks that reach it.
 * @param props The drawn tree.
 * @returns The tree with the inspector.
 */
export function PhoenixInspector(props: { children: JSX.Element }) {
	const [inspected, setInspected] = createSignal<Inspected | null>(null);

	function inspect(event: PointerEvent) {
		const element = event.altKey ? nodeAt(event.target as Element) : undefined;
		const node = element && drawn.get(element);

		if (!element || !node) {
			setInspected(null);
			return;
		}

		setInspected({ node, target: nearestTarget(element), x: event.clientX, y: event.clientY });
	}

	return (
		<div
			class='phoenix-inspected'
			onPointerMove={inspect}
			onPointerLeave={() => setInspected(null)}
		>
			{props.children}
			<Show when={inspected()}>
				{(shown) => (
					<Portal>
						<div
							class='phoenix-inspector'
							style={{
								left: `${Math.min(shown().x + 12, innerWidth - INSPECTOR_WIDTH - 8)}px`,
								top: `${Math.min(shown().y + 12, innerHeight - 280)}px`,
							}}
							role='tooltip'
						>
							<b>{shown().node.kind}</b>
							<Show when={accessibilityId(shown().node)}>
								{(id) => <div>id {id()}</div>}
							</Show>
							<div>insert target {shown().target ?? 'none above this node'}</div>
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
