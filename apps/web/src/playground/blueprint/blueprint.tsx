import './blueprint.css';

import {
	For,
	Show,
	createEffect,
	createMemo,
	createSignal,
	createStore,
	flush,
	onSettled,
	snapshot,
} from 'solid-js';

import type { Session } from '~/playground/session';
import { Button, Tooltip } from '~/ui';

import {
	type Graph,
	type Layout,
	type Pin,
	type PaletteItem,
	type Spec,
	type Values,
	layoutOf,
	palette,
	refresh,
	specOf,
	toGraph,
	toLua,
} from './engine';
import {
	type PinEnd,
	type PinOffsets,
	type PinSide,
	type Point,
	compatible,
	curve,
	follow,
	pinKey,
	wireColor,
} from './geometry';
import { GraphNode } from './graph-node';
import { Palette } from './palette';

type BlueprintProps = { session: Session };
type DragWire = PinEnd & { side: PinSide; point: Point };
type View = { x: number; y: number; zoom: number };
type Sources = { source: string; ready: boolean; generation: number; layout: Layout };

const MIN_ZOOM = 0.25;
const MAX_ZOOM = 1.6;
const ZOOM_STEP = 0.0015;
const COMMIT_DELAY_MS = 300;
const WHEEL_SETTLE_MS = 160;
const NODE_WIDTH = 260;
const NODE_HEIGHT = 160;

/**
 * A readable message from a thrown value.
 * @param cause What was thrown.
 * @returns Its message.
 */
function failure(cause: unknown): string {
	return cause instanceof Error ? cause.message : String(cause);
}

/**
 * Default values for a new node: the item's own values, then every field's default.
 * @param item The palette item being added.
 * @returns The node's starting values.
 */
function defaults(item: PaletteItem): Values {
	const spec = specOf(item.type, item.values, false);
	const values = { ...item.values };

	for (const field of spec.fields) {
		values[field.name] ??= field.control.default;
	}

	return values;
}

/**
 * The node-graph editor: draws the session's code as nodes and wires, and writes edits back as code.
 * @param props The playground session whose source the graph mirrors.
 * @returns The palette and the canvas.
 */
export function Blueprint(props: BlueprintProps) {
	const [graph, setGraph] = createStore<Graph>({ nodes: [], links: [] });
	const [offsets, setOffsets] = createStore<Record<number, PinOffsets>>({});
	const [view, setView] = createSignal<View>({ x: 40, y: 40, zoom: 0.85 });
	const [selected, setSelected] = createSignal<number | null>(null);
	const [dragWire, setDragWire] = createSignal<DragWire | null>(null);
	const [error, setError] = createSignal<string | null>(null);
	const [panning, setPanning] = createSignal(false);
	const [moving, setMoving] = createSignal(false);
	let canvas: HTMLDivElement | undefined;
	let graphSource = '';
	let ownLua: string | null = null;
	let seenGeneration = 0;
	let pendingCommit: ReturnType<typeof setTimeout> | undefined;
	let wheelSettle: ReturnType<typeof setTimeout> | undefined;

	const categories = createMemo(() => (props.session.ready ? palette() : []));
	const nodesById = createMemo(() => new Map(graph.nodes.map((node) => [node.id, node])));
	const linkedPins = createMemo(() => {
		const map = new Map<number, Set<string>>();

		function add(node: number, key: string) {
			const keys = map.get(node) ?? new Set<string>();

			keys.add(key);
			map.set(node, keys);
		}

		for (const link of graph.links) {
			add(link.from.node, pinKey('out', link.from.pin));
			add(link.to.node, pinKey('in', link.to.pin));
		}

		return map;
	});
	const specs = createMemo(() => {
		const map = new Map<number, Spec>();

		for (const node of graph.nodes) {
			const calleeLinked = linkedPins().get(node.id)?.has(pinKey('in', 'callee')) ?? false;

			map.set(node.id, specOf(node.type, node.values, calleeLinked));
		}

		return map;
	});

	function pinPoint(node: number, side: PinSide, pin: string): Point | undefined {
		const owner = nodesById().get(node);
		const offset = offsets[node]?.[pinKey(side, pin)];

		return owner && offset ? { x: owner.x + offset.x, y: owner.y + offset.y } : undefined;
	}

	const wires = createMemo(() => {
		const drawn: { key: string; d: string; color: string }[] = [];

		for (const link of graph.links) {
			const from = pinPoint(link.from.node, 'out', link.from.pin);
			const to = pinPoint(link.to.node, 'in', link.to.pin);

			if (!from || !to) {
				continue;
			}

			const kind =
				specs()
					.get(link.from.node)
					?.outputs.find((pin) => pin.name === link.from.pin)?.kind ?? 'any';

			drawn.push({
				key: `${link.from.node}:${link.from.pin}>${link.to.node}:${link.to.pin}`,
				d: curve(from, to),
				color: wireColor(kind),
			});
		}

		return drawn;
	});
	const pendingWire = createMemo(() => {
		const wire = dragWire();
		const start = wire && pinPoint(wire.node, wire.side, wire.pin);

		if (!wire || !start) {
			return undefined;
		}

		const [from, to] = wire.side === 'out' ? [start, wire.point] : [wire.point, start];

		return { d: curve(from, to), color: wireColor(wire.kind) };
	});

	function rebuild(source: string, layout: Layout, base: Graph | null) {
		try {
			const next =
				base && base.nodes.length > 0 ? refresh(base, source) : toGraph(source, layout);

			setGraph((draft) => {
				draft.nodes = next.nodes;
				draft.links = next.links;
			});
			graphSource = source;
			setError(null);
		} catch (cause) {
			setError(`This code can't be drawn yet: ${failure(cause)}`);
		}
	}

	createEffect(
		(): Sources => ({
			source: props.session.source,
			ready: props.session.ready,
			generation: props.session.blueprintGeneration,
			layout: props.session.layout,
		}),
		(next) => {
			if (!next.ready) {
				return;
			}

			const reset = next.generation !== seenGeneration;

			seenGeneration = next.generation;

			if (reset) {
				ownLua = null;
				graphSource = '';
				rebuild(next.source, next.layout, null);
			} else if (next.source !== ownLua && next.source !== graphSource) {
				rebuild(next.source, next.layout, snapshot(graph));
			}
		},
	);

	function commitNow() {
		clearTimeout(pendingCommit);
		flush();

		try {
			const lua = toLua(snapshot(graph), graphSource);

			setError(null);

			if (lua === props.session.source) {
				return;
			}

			ownLua = lua;
			props.session.replaceSource(lua);
		} catch (cause) {
			setError(`Not valid yet: ${failure(cause)}`);
		}
	}

	function commitSoon() {
		clearTimeout(pendingCommit);
		pendingCommit = setTimeout(commitNow, COMMIT_DELAY_MS);
	}

	function saveLayout() {
		flush();
		props.session.layout = layoutOf(snapshot(graph));
	}

	function worldPoint(event: PointerEvent): Point {
		const box = canvas?.getBoundingClientRect();
		const { x, y, zoom } = view();

		return box
			? { x: (event.clientX - box.left - x) / zoom, y: (event.clientY - box.top - y) / zoom }
			: { x: 0, y: 0 };
	}

	function updateNode(id: number, change: (node: Graph['nodes'][number]) => void) {
		setGraph((draft) => {
			const node = draft.nodes.find((candidate) => candidate.id === id);

			if (node) {
				change(node);
			}
		});
	}

	function dragNode(event: PointerEvent, id: number) {
		if ((event.target as HTMLElement).closest('button')) {
			return;
		}

		event.preventDefault();
		event.stopPropagation();
		const node = nodesById().get(id);

		if (!node) {
			return;
		}

		setSelected(id);
		const element = (event.target as HTMLElement).closest('.graph-node');
		const start = { x: event.clientX, y: event.clientY, nodeX: node.x, nodeY: node.y };
		const zoom = view().zoom;
		let moved = false;

		element?.classList.add('dragging');
		follow(
			(next) => {
				moved = true;
				updateNode(id, (draft) => {
					draft.x = Math.round(start.nodeX + (next.clientX - start.x) / zoom);
					draft.y = Math.round(start.nodeY + (next.clientY - start.y) / zoom);
				});
			},
			() => {
				element?.classList.remove('dragging');

				if (!moved) {
					return;
				}

				updateNode(id, (draft) => (draft.moved = true));
				saveLayout();
			},
		);
	}

	function connect(output: PinEnd, input: PinEnd): boolean {
		if (output.node === input.node || !compatible(output.kind, input.kind)) {
			return false;
		}

		const exec = output.kind === 'exec';

		setGraph((draft) => {
			draft.links = draft.links.filter((link) =>
				exec
					? !(link.from.node === output.node && link.from.pin === output.pin)
					: !(link.to.node === input.node && link.to.pin === input.pin),
			);
			draft.links.push({
				from: { node: output.node, pin: output.pin },
				to: { node: input.node, pin: input.pin },
			});
		});

		return true;
	}

	function startWire(event: PointerEvent, node: number, side: PinSide, pin: Pin) {
		event.preventDefault();
		event.stopPropagation();
		let origin: PinEnd & { side: PinSide } = { node, side, pin: pin.name, kind: pin.kind };
		let changed = false;

		if (side === 'in' && pin.kind !== 'exec') {
			const existing = graph.links.find(
				(link) => link.to.node === node && link.to.pin === pin.name,
			);

			if (existing) {
				const from = { ...existing.from };

				setGraph((draft) => {
					draft.links = draft.links.filter(
						(link) => !(link.to.node === node && link.to.pin === pin.name),
					);
				});
				origin = { node: from.node, side: 'out', pin: from.pin, kind: pin.kind };
				changed = true;
			}
		}

		setDragWire({ ...origin, point: worldPoint(event) });
		follow(
			(next) => setDragWire((wire) => (wire ? { ...wire, point: worldPoint(next) } : wire)),
			(released) => {
				const target = document
					.elementFromPoint(released.clientX, released.clientY)
					?.closest<HTMLElement>('.pin-dot');

				setDragWire(null);

				if (target && target.dataset.side !== origin.side) {
					const other = {
						node: Number(target.dataset.node),
						pin: target.dataset.pin ?? '',
						kind: target.dataset.kind ?? 'any',
					};
					const [output, input] =
						origin.side === 'out' ? [origin, other] : [other, origin];

					changed = connect(output, input) || changed;
				}

				if (changed) {
					commitNow();
				}
			},
		);
	}

	function removeNode(id: number) {
		setGraph((draft) => {
			draft.nodes = draft.nodes.filter((node) => node.id !== id);
			draft.links = draft.links.filter(
				(link) => link.from.node !== id && link.to.node !== id,
			);
		});

		if (selected() === id) {
			setSelected(null);
		}

		commitNow();
	}

	function addNode(item: PaletteItem) {
		const box = canvas?.getBoundingClientRect();
		const { x: viewX, y: viewY, zoom } = view();
		const id = Math.max(0, ...graph.nodes.map((node) => node.id)) + 1;
		const spread = (graph.nodes.length % 5) * 24;
		const x = box ? (box.width / 2 - viewX) / zoom - 120 + spread : 0;
		const y = box ? (box.height / 3 - viewY) / zoom + spread : 0;

		setGraph((draft) => {
			draft.nodes.push({
				id,
				type: item.type,
				key: '',
				x: Math.round(x),
				y: Math.round(y),
				values: defaults(item),
				moved: true,
			});
		});
		setSelected(id);
	}

	// UNKNOWN: node values are untyped Lua literals from the engine.
	function changeValue(id: number, name: string, value: unknown) {
		updateNode(id, (draft) => (draft.values[name] = value));
		commitSoon();
	}

	function pan(event: PointerEvent) {
		if (event.target !== canvas && !(event.target as Element).closest('.graph-wires')) {
			return;
		}

		setSelected(null);
		setPanning(true);
		const start = { x: event.clientX, y: event.clientY, view: view() };

		follow(
			(next) =>
				setView({
					...start.view,
					x: start.view.x + next.clientX - start.x,
					y: start.view.y + next.clientY - start.y,
				}),
			() => setPanning(false),
		);
	}

	function zoom(event: WheelEvent) {
		event.preventDefault();
		const box = canvas?.getBoundingClientRect();

		if (!box) {
			return;
		}

		setMoving(true);
		clearTimeout(wheelSettle);
		wheelSettle = setTimeout(() => setMoving(false), WHEEL_SETTLE_MS);

		if (!event.ctrlKey && !event.metaKey) {
			setView((current) => ({
				...current,
				x: current.x - event.deltaX,
				y: current.y - event.deltaY,
			}));

			return;
		}

		const cursor = { x: event.clientX - box.left, y: event.clientY - box.top };

		setView((current) => {
			const next = Math.max(
				MIN_ZOOM,
				Math.min(MAX_ZOOM, current.zoom * (1 - event.deltaY * ZOOM_STEP * 4)),
			);

			return {
				zoom: next,
				x: cursor.x - ((cursor.x - current.x) * next) / current.zoom,
				y: cursor.y - ((cursor.y - current.y) * next) / current.zoom,
			};
		});
	}

	function fit() {
		const box = canvas?.getBoundingClientRect();

		if (!box || graph.nodes.length === 0) {
			return;
		}

		const left = Math.min(...graph.nodes.map((node) => node.x));
		const top = Math.min(...graph.nodes.map((node) => node.y));
		const right = Math.max(...graph.nodes.map((node) => node.x + NODE_WIDTH));
		const bottom = Math.max(...graph.nodes.map((node) => node.y + NODE_HEIGHT));
		const next = Math.max(
			MIN_ZOOM,
			Math.min(
				1,
				Math.min(box.width / (right - left + 80), box.height / (bottom - top + 80)),
			),
		);

		setView({ zoom: next, x: 40 - left * next, y: 40 - top * next });
	}

	function tidy() {
		const layout: Layout = { version: 1, positions: {} };

		props.session.layout = layout;
		rebuild(props.session.source, layout, null);
	}

	function keydown(event: KeyboardEvent) {
		const id = selected();

		if (!['Delete', 'Backspace'].includes(event.key) || id === null) {
			return;
		}

		if (
			event.target instanceof Element &&
			event.target.closest('input, select, textarea, [contenteditable]')
		) {
			return;
		}

		event.preventDefault();
		removeNode(id);
	}

	onSettled(() => {
		window.addEventListener('keydown', keydown);
		canvas?.addEventListener('wheel', zoom, { passive: false });

		return () => {
			window.removeEventListener('keydown', keydown);
			canvas?.removeEventListener('wheel', zoom);
			clearTimeout(pendingCommit);
			clearTimeout(wheelSettle);
		};
	});

	return (
		<div class='graph-shell'>
			<Palette categories={categories()} add={addNode} />
			<div
				ref={(element) => (canvas = element)}
				class={['graph-canvas', { panning: panning(), moving: moving() }]}
				onPointerDown={pan}
				role='presentation'
			>
				<div
					class='graph-world'
					style={{
						transform: `translate(${view().x}px, ${view().y}px) scale(${view().zoom})`,
					}}
				>
					<svg class='graph-wires' aria-hidden='true'>
						<For each={wires()} keyed={(wire) => wire.key}>
							{(wire) => (
								<path
									class='graph-wire'
									d={wire().d}
									style={{ stroke: wire().color }}
								/>
							)}
						</For>
						<Show when={pendingWire()}>
							{(wire) => (
								<path
									class='graph-wire graph-wire-pending'
									d={wire().d}
									style={{ stroke: wire().color }}
								/>
							)}
						</Show>
					</svg>
					<For each={graph.nodes} keyed={(node) => node.id}>
						{(node) => (
							<Show when={specs().get(node().id)}>
								{(spec) => (
									<GraphNode
										node={node()}
										spec={spec()}
										linked={linkedPins().get(node().id) ?? new Set()}
										selected={selected() === node().id}
										select={() => setSelected(node().id)}
										drag={(event) => dragNode(event, node().id)}
										wire={(event, side, pin) =>
											startWire(event, node().id, side, pin)
										}
										change={(name, value) =>
											changeValue(node().id, name, value)
										}
										remove={() => removeNode(node().id)}
										measured={(next) =>
											setOffsets((draft) => void (draft[node().id] = next))
										}
									/>
								)}
							</Show>
						)}
					</For>
				</div>
				<div class='graph-actions'>
					<Tooltip
						class='graph-help'
						data-variant='secondary'
						data-size='sm'
						label='Drag a pin to wire it. Drag or scroll to pan, ⌘-scroll to zoom. Delete removes the selected node.'
						side='bottom'
						aria-label='Canvas controls'
					>
						?
					</Tooltip>
					<Button variant='secondary' size='sm' onClick={fit}>
						Fit
					</Button>
					<Button variant='secondary' size='sm' onClick={tidy}>
						Tidy
					</Button>
				</div>
				<Show when={error()}>
					<div class='graph-error' role='status'>
						{error()}
					</div>
				</Show>
			</div>
		</div>
	);
}
