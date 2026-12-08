<script lang="ts">
	import { untrack } from "svelte";
	import type { Session } from "../session.svelte.ts";
	import GraphNode, { pinKey, type PinOffsets, type PinSide } from "./GraphNode.svelte";
	import { layoutOf, palette, refresh, specOf, toGraph, toLua, type Category, type Graph, type PaletteItem, type Pin, type Spec } from "./engine.ts";

	let { session }: { session: Session } = $props();

	const MIN_ZOOM = 0.25;
	const MAX_ZOOM = 1.6;
	const ZOOM_STEP = 0.0015;
	const WIRE_BEND = 0.5;
	const MIN_BEND = 40;
	const COMMIT_DELAY_MS = 300;
	const PIN_COLORS: Record<string, string> = { exec: "#f2f3f5", any: "#a3a6aa" };

	type DragWire = { node: number; side: PinSide; pin: string; kind: string; point: { x: number; y: number } };

	let graph = $state<Graph>({ nodes: [], links: [] });
	let offsets = $state<Record<number, PinOffsets>>({});
	let view = $state({ x: 40, y: 40, zoom: 0.85 });
	let selected = $state<number | null>(null);
	let dragWire = $state<DragWire | null>(null);
	let error = $state<string | null>(null);
	let query = $state("");
	let panning = $state(false);
	let moving = $state(false);
	let canvas = $state<HTMLDivElement>();

	let graphSource = "";
	let ownLua: string | null = null;
	let pendingCommit: ReturnType<typeof setTimeout> | undefined;
	let wheelSettle: ReturnType<typeof setTimeout> | undefined;
	const WHEEL_SETTLE_MS = 160;

	const categories = $derived<Category[]>(session.ready ? palette() : []);
	const itemColors = $derived(new Map(categories.flatMap((category) => category.items.map((item) => [item, colorOf(item)] as const))));
	const shownCategories = $derived(
		categories
			.map((category) => ({ ...category, items: category.items.filter((item) => `${item.label} ${item.description}`.toLowerCase().includes(query.trim().toLowerCase())) }))
			.filter((category) => category.items.length > 0),
	);

	function colorOf(item: PaletteItem): string {
		try {
			return specOf(item.type, item.values, false).color;
		} catch {
			return "#5865f2";
		}
	}

	const linkedPins = $derived.by(() => {
		const map = new Map<number, Set<string>>();
		const add = (node: number, key: string) => {
			if (!map.has(node)) map.set(node, new Set());
			map.get(node)?.add(key);
		};
		for (const link of graph.links) {
			add(link.from.node, pinKey("out", link.from.pin));
			add(link.to.node, pinKey("in", link.to.pin));
		}
		return map;
	});

	const specs = $derived.by(() => {
		const map = new Map<number, Spec>();
		for (const node of graph.nodes) map.set(node.id, specOf(node.type, node.values, linkedPins.get(node.id)?.has(pinKey("in", "callee")) ?? false));
		return map;
	});

	const nodesById = $derived(new Map(graph.nodes.map((node) => [node.id, node])));

	function pinPoint(node: number, side: PinSide, pin: string) {
		const owner = nodesById.get(node);
		const offset = offsets[node]?.[pinKey(side, pin)];
		if (!owner || !offset) return undefined;
		return { x: owner.x + offset.x, y: owner.y + offset.y };
	}

	function curve(from: { x: number; y: number }, to: { x: number; y: number }) {
		const bend = Math.max(MIN_BEND, Math.abs(to.x - from.x) * WIRE_BEND);
		return `M ${from.x} ${from.y} C ${from.x + bend} ${from.y}, ${to.x - bend} ${to.y}, ${to.x} ${to.y}`;
	}

	const wires = $derived.by(() => {
		const drawn: { key: string; d: string; color: string }[] = [];
		for (const link of graph.links) {
			const from = pinPoint(link.from.node, "out", link.from.pin);
			const to = pinPoint(link.to.node, "in", link.to.pin);
			if (!from || !to) continue;
			const kind = specs.get(link.from.node)?.outputs.find((pin) => pin.name === link.from.pin)?.kind ?? "any";
			drawn.push({ key: `${link.from.node}:${link.from.pin}>${link.to.node}:${link.to.pin}`, d: curve(from, to), color: PIN_COLORS[kind] ?? PIN_COLORS.any });
		}
		return drawn;
	});

	const pendingWire = $derived.by(() => {
		if (!dragWire) return undefined;
		const start = pinPoint(dragWire.node, dragWire.side, dragWire.pin);
		if (!start) return undefined;
		const [from, to] = dragWire.side === "out" ? [start, dragWire.point] : [dragWire.point, start];
		return { d: curve(from, to), color: PIN_COLORS[dragWire.kind] ?? PIN_COLORS.any };
	});

	function failure(cause: unknown): string {
		return cause instanceof Error ? cause.message : String(cause);
	}

	function rebuild(source: string) {
		try {
			graph = graph.nodes.length > 0 ? refresh($state.snapshot(graph), source) : toGraph(source, session.layout);
			graphSource = source;
			error = null;
		} catch (cause) {
			error = `This code can't be drawn yet: ${failure(cause)}`;
		}
	}

	$effect(() => {
		const source = session.source;
		const ready = session.ready;
		if (!ready || source === ownLua || source === graphSource) return;
		untrack(() => rebuild(source));
	});

	$effect(() => {
		const generation = session.blueprintGeneration;
		untrack(() => {
			if (generation === 0) return;
			graph = { nodes: [], links: [] };
			graphSource = "";
			ownLua = null;
			rebuild(session.source);
		});
	});

	function commitNow() {
		clearTimeout(pendingCommit);
		try {
			const lua = toLua($state.snapshot(graph), graphSource);
			error = null;
			if (lua === session.source) return;
			ownLua = lua;
			session.replaceSource(lua);
		} catch (cause) {
			error = `Not valid yet: ${failure(cause)}`;
		}
	}

	function commitSoon() {
		clearTimeout(pendingCommit);
		pendingCommit = setTimeout(commitNow, COMMIT_DELAY_MS);
	}

	function saveLayout() {
		session.layout = layoutOf($state.snapshot(graph));
	}

	function worldPoint(event: PointerEvent) {
		const box = canvas?.getBoundingClientRect();
		if (!box) return { x: 0, y: 0 };
		return { x: (event.clientX - box.left - view.x) / view.zoom, y: (event.clientY - box.top - view.y) / view.zoom };
	}

	function follow(move: (event: PointerEvent) => void, up: (event: PointerEvent) => void) {
		const stop = (event: PointerEvent) => {
			window.removeEventListener("pointermove", move);
			window.removeEventListener("pointerup", stop);
			up(event);
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", stop);
	}

	function dragNode(event: PointerEvent, id: number) {
		if ((event.target as HTMLElement).closest("button")) return;
		event.preventDefault();
		event.stopPropagation();
		const node = nodesById.get(id);
		if (!node) return;
		selected = id;
		const element = (event.currentTarget as HTMLElement).closest(".graph-node");
		element?.classList.add("dragging");
		const start = { x: event.clientX, y: event.clientY, nodeX: node.x, nodeY: node.y };
		let moved = false;
		follow(
			(next) => {
				moved = true;
				node.x = Math.round(start.nodeX + (next.clientX - start.x) / view.zoom);
				node.y = Math.round(start.nodeY + (next.clientY - start.y) / view.zoom);
			},
			() => {
				element?.classList.remove("dragging");
				if (!moved) return;
				node.moved = true;
				saveLayout();
			},
		);
	}

	function compatible(from: string, to: string) {
		return from === "exec" || to === "exec" ? from === to : true;
	}

	function connect(output: { node: number; pin: string; kind: string }, input: { node: number; pin: string; kind: string }) {
		if (output.node === input.node || !compatible(output.kind, input.kind)) return false;
		const exec = output.kind === "exec";
		graph.links = graph.links.filter((link) =>
			exec ? !(link.from.node === output.node && link.from.pin === output.pin) : !(link.to.node === input.node && link.to.pin === input.pin),
		);
		graph.links.push({ from: { node: output.node, pin: output.pin }, to: { node: input.node, pin: input.pin } });
		return true;
	}

	function startWire(event: PointerEvent, node: number, side: PinSide, pin: Pin) {
		event.preventDefault();
		event.stopPropagation();
		let origin = { node, side, pin: pin.name, kind: pin.kind };
		let changed = false;
		if (side === "in" && pin.kind !== "exec") {
			const existing = graph.links.find((link) => link.to.node === node && link.to.pin === pin.name);
			if (existing) {
				graph.links = graph.links.filter((link) => link !== existing);
				origin = { node: existing.from.node, side: "out", pin: existing.from.pin, kind: pin.kind };
				changed = true;
			}
		}
		dragWire = { ...origin, point: worldPoint(event) };
		follow(
			(next) => {
				if (dragWire) dragWire.point = worldPoint(next);
			},
			(released) => {
				const target = document.elementFromPoint(released.clientX, released.clientY)?.closest<HTMLElement>(".pin-dot");
				dragWire = null;
				if (target && target.dataset.side !== origin.side) {
					const other = { node: Number(target.dataset.node), pin: target.dataset.pin ?? "", kind: target.dataset.kind ?? "any" };
					const [output, input] = origin.side === "out" ? [origin, other] : [other, origin];
					changed = connect(output, input) || changed;
				}
				if (changed) commitNow();
			},
		);
	}

	function removeNode(id: number) {
		graph.nodes = graph.nodes.filter((node) => node.id !== id);
		graph.links = graph.links.filter((link) => link.from.node !== id && link.to.node !== id);
		if (selected === id) selected = null;
		commitNow();
	}

	function defaults(item: PaletteItem) {
		const spec = specOf(item.type, item.values, false);
		const values = { ...item.values };
		for (const field of spec.fields) values[field.name] ??= field.control.default;
		return values;
	}

	function addNode(item: PaletteItem) {
		const box = canvas?.getBoundingClientRect();
		const id = Math.max(0, ...graph.nodes.map((node) => node.id)) + 1;
		const spread = (graph.nodes.length % 5) * 24;
		const x = box ? (box.width / 2 - view.x) / view.zoom - 120 + spread : 0;
		const y = box ? (box.height / 3 - view.y) / view.zoom + spread : 0;
		graph.nodes.push({ id, type: item.type, key: "", x: Math.round(x), y: Math.round(y), values: defaults(item), moved: true });
		selected = id;
	}

	function changeValue(id: number, name: string, value: unknown) {
		const node = nodesById.get(id);
		if (!node) return;
		node.values[name] = value;
		commitSoon();
	}

	function pan(event: PointerEvent) {
		if (event.target !== event.currentTarget && !(event.target as Element).closest(".graph-wires")) return;
		selected = null;
		panning = true;
		const start = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
		follow(
			(next) => {
				view.x = start.viewX + next.clientX - start.x;
				view.y = start.viewY + next.clientY - start.y;
			},
			() => (panning = false),
		);
	}

	function zoom(event: WheelEvent) {
		event.preventDefault();
		const box = canvas?.getBoundingClientRect();
		if (!box) return;
		moving = true;
		clearTimeout(wheelSettle);
		wheelSettle = setTimeout(() => (moving = false), WHEEL_SETTLE_MS);
		if (!event.ctrlKey && !event.metaKey) {
			view.x -= event.deltaX;
			view.y -= event.deltaY;
			return;
		}
		const cursor = { x: event.clientX - box.left, y: event.clientY - box.top };
		const next = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, view.zoom * (1 - event.deltaY * ZOOM_STEP * 4)));
		view.x = cursor.x - ((cursor.x - view.x) * next) / view.zoom;
		view.y = cursor.y - ((cursor.y - view.y) * next) / view.zoom;
		view.zoom = next;
	}

	function fit() {
		const box = canvas?.getBoundingClientRect();
		if (!box || graph.nodes.length === 0) return;
		const left = Math.min(...graph.nodes.map((node) => node.x));
		const top = Math.min(...graph.nodes.map((node) => node.y));
		const right = Math.max(...graph.nodes.map((node) => node.x + 260));
		const bottom = Math.max(...graph.nodes.map((node) => node.y + 160));
		const next = Math.max(MIN_ZOOM, Math.min(1, Math.min(box.width / (right - left + 80), box.height / (bottom - top + 80))));
		view = { zoom: next, x: 40 - left * next, y: 40 - top * next };
	}

	function tidy() {
		session.layout = { version: 1, positions: {} };
		graph = toGraph(session.source, session.layout);
		graphSource = session.source;
	}

	function keydown(event: KeyboardEvent) {
		if (!["Delete", "Backspace"].includes(event.key) || selected === null) return;
		if (event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable]")) return;
		event.preventDefault();
		removeNode(selected);
	}
</script>

<svelte:window onkeydown={keydown} />

<div class="graph-shell" data-liquid-glass-overlay="true">
	<aside class="graph-palette">
		<input class="graph-search" placeholder="Search nodes" bind:value={query} />
		<div class="graph-palette-list">
			{#each shownCategories as category (category.name)}
				<div class="graph-category">{category.name}</div>
				{#each category.items as item (`${category.name}:${item.label}`)}
					<button class="graph-palette-item" type="button" title={item.description} style:--node={itemColors.get(item) ?? "#5865f2"} onclick={() => addNode(item)}>{item.label}</button>
				{/each}
			{/each}
		</div>
	</aside>
	<div class="graph-canvas" class:panning class:moving bind:this={canvas} onpointerdown={pan} onwheel={zoom} role="presentation">
		<div class="graph-world" style:transform="translate({view.x}px, {view.y}px) scale({view.zoom})">
			<svg class="graph-wires" aria-hidden="true">
				{#each wires as wire (wire.key)}<path class="graph-wire" d={wire.d} stroke={wire.color} />{/each}
				{#if pendingWire}<path class="graph-wire graph-wire-pending" d={pendingWire.d} stroke={pendingWire.color} />{/if}
			</svg>
			{#each graph.nodes as node (node.id)}
				{@const spec = specs.get(node.id)}
				{#if spec}
					<GraphNode
						{node}
						{spec}
						linked={linkedPins.get(node.id) ?? new Set()}
						selected={selected === node.id}
						select={() => (selected = node.id)}
						drag={(event) => dragNode(event, node.id)}
						wire={(event, side, pin) => startWire(event, node.id, side, pin)}
						change={(name, value) => changeValue(node.id, name, value)}
						remove={() => removeNode(node.id)}
						measured={(next) => (offsets[node.id] = next)}
					/>
				{/if}
			{/each}
		</div>
		<div class="graph-actions">
			<button type="button" class="glass-button" onclick={fit}>Fit</button>
			<button type="button" class="glass-button" onclick={tidy}>Tidy</button>
		</div>
		{#if error}<div class="graph-error">{error}</div>{/if}
		<div class="graph-hint">Drag from a pin to wire it. Drag the background or scroll to pan, pinch or ⌘-scroll to zoom. Select a node and press Delete to remove it.</div>
	</div>
</div>
