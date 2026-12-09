<script lang="ts">
	import "./flow.css";
	import type { Session } from "../session.svelte.ts";
	import Inspector from "./Inspector.svelte";
	import PickMenu from "./PickMenu.svelte";
	import { applyEdits, categoryColor, flowPalette, readFlow, type Edit, type Flow, type Lane, type PaletteItem, type Step } from "./engine.ts";
	import { arranged, autoLayout, poolKey, relativeTo, remap, type Insertion, type Point, type Scene, type SceneEdge, type SceneNode } from "./scene.ts";

	let { session }: { session: Session } = $props();

	const MIN_ZOOM = 0.4;
	const MAX_ZOOM = 1.6;
	const DRAG_THRESHOLD = 4;
	const STAGE_PAD = 40;
	const SNAP_DISTANCE = 64;

	type Menu = { x: number; y: number; group: string | null; triggers: boolean; insert: Insertion | null };
	type Drag = { key: string; startX: number; startY: number; origin: Point; moved: boolean; pointer: string | null };
	type Action = { label: string; run: () => void; danger?: boolean; shortcut?: string } | null;
	type Context = { x: number; y: number; actions: Action[] };
	type DropTarget = { insert: Insertion | null; edge?: string; node?: string; pool?: string; at: Point };
	type Staged = { item: PaletteItem; x: number; y: number; target: DropTarget | null };

	let selected = $state<string | null>(null);
	let menu = $state<Menu | null>(null);
	let failure = $state<string | null>(null);
	let zoom = $state(1);
	let drag = $state<Drag | null>(null);
	let live = $state<Point | null>(null);
	let hoveredEdge = $state<string | null>(null);
	let wire = $state<{ from: Point; to: Point } | null>(null);
	let viewport = $state<HTMLDivElement>();
	let root = $state<HTMLDivElement>();
	let context = $state<Context | null>(null);
	let clipboard = $state<string | null>(null);
	let panning = $state(false);
	let staged = $state<Staged | null>(null);

	const read = $derived.by((): { flow: Flow } | { error: string } | null => {
		if (!session.ready) return null;
		try {
			return { flow: readFlow(session.source) };
		} catch (error) {
			return { error: error instanceof Error ? error.message : String(error) };
		}
	});
	const flow = $derived(read && "flow" in read ? read.flow : null);
	const auto = $derived(flow ? autoLayout(flow, "Plugin") : null);
	const base = $derived(auto ? arranged(auto, session.flowPositions) : null);
	const scene = $derived.by((): Scene | null => {
		if (!auto || !base || !drag?.moved || !live) return base;
		return arranged(auto, { ...session.flowPositions, [drag.key]: relativeTo(base, drag.key, live.x, live.y) });
	});
	const nodes = $derived(new Map(scene?.nodes.map((node) => [node.key, node]) ?? []));
	const pools = $derived(new Map(scene?.pools.map((pool) => [pool.key, pool]) ?? []));

	const selectedNode = $derived(selected ? (nodes.get(selected) ?? null) : null);
	const selectedPool = $derived(selected ? (pools.get(selected) ?? null) : null);
	const selectedStep = $derived<Step | null>(selectedNode?.step ?? null);
	const selectedLane = $derived<Lane | null>(selectedPool?.lane ?? null);
	const rootEnd = $derived(flow?.lanes.find((lane) => lane.kind === "setup")?.branches[0]?.end ?? 0);

	function edit(...edits: Edit[]) {
		try {
			const next = applyEdits(session.source, edits);
			failure = null;
			session.flowPositions = remap(session.flowPositions, edits);
			if (next !== session.source) session.replaceSource(next);
		} catch (error) {
			failure = error instanceof Error ? error.message : String(error);
		}
	}

	function stagePoint(clientX: number, clientY: number): Point {
		const box = viewport?.getBoundingClientRect();
		return {
			x: (clientX - (box?.left ?? 0) + (viewport?.scrollLeft ?? 0) - STAGE_PAD) / zoom,
			y: (clientY - (box?.top ?? 0) + (viewport?.scrollTop ?? 0) - STAGE_PAD) / zoom,
		};
	}

	function rootPoint(clientX: number, clientY: number): Point {
		const box = root?.getBoundingClientRect();
		return { x: clientX - (box?.left ?? 0), y: clientY - (box?.top ?? 0) };
	}

	function openMenu(clientX: number, clientY: number, options: Omit<Menu, "x" | "y">) {
		const point = rootPoint(clientX, clientY);
		const box = root?.getBoundingClientRect();
		menu = { ...options, x: Math.max(8, Math.min(point.x, (box?.width ?? 400) - 348)), y: Math.max(8, Math.min(point.y, (box?.height ?? 400) - 380)) };
	}

	function pick(item: PaletteItem) {
		if (!menu) return;
		const explicit = menu.insert;
		const box = root?.getBoundingClientRect();
		const origin = { x: menu.x + (box?.left ?? 0), y: menu.y + (box?.top ?? 0) };
		menu = null;
		if (explicit && !item.trigger) {
			edit({ op: "insert", block: explicit.block, index: explicit.index, lua: item.lua });
			selected = `step|${explicit.block}/statements/${explicit.index}`;
			return;
		}
		stage(item, origin.x, origin.y);
	}

	function stage(item: PaletteItem, clientX: number, clientY: number) {
		selected = null;
		context = null;
		staged = { item, x: clientX, y: clientY, target: null };
		window.addEventListener("pointermove", followCursor);
		window.addEventListener("pointerdown", placeStaged, { capture: true });
		window.addEventListener("contextmenu", cancelStaged, { capture: true });
	}

	function unstage() {
		window.removeEventListener("pointermove", followCursor);
		window.removeEventListener("pointerdown", placeStaged, { capture: true });
		window.removeEventListener("contextmenu", cancelStaged, { capture: true });
		staged = null;
		hoveredEdge = null;
	}

	function cancelStaged(event: Event) {
		event.preventDefault();
		event.stopPropagation();
		unstage();
	}

	function insideViewport(clientX: number, clientY: number): boolean {
		const box = viewport?.getBoundingClientRect();
		return Boolean(box && clientX >= box.left && clientX <= box.right && clientY >= box.top && clientY <= box.bottom);
	}

	function nearestEdge(at: Point): SceneEdge | null {
		let best: SceneEdge | null = null;
		let distance = SNAP_DISTANCE;
		for (const item of scene?.edges ?? []) {
			const plus = item.insert ? geometry(item)?.plus : undefined;
			if (!plus) continue;
			const gap = Math.hypot(plus.x - at.x, plus.y - at.y);
			if (gap < distance) {
				distance = gap;
				best = item;
			}
		}
		return best;
	}

	function laneEnd(key: string): Insertion | null {
		const branch = pools.get(key)?.lane?.branches[0];
		return branch ? { block: branch.block, index: branch.end } : null;
	}

	function dropTarget(clientX: number, clientY: number, trigger: boolean): DropTarget | null {
		if (!insideViewport(clientX, clientY)) return null;
		const at = stagePoint(clientX, clientY);
		if (trigger) return { insert: null, at };
		const element = document.elementFromPoint(clientX, clientY);
		const edgeKey = element?.closest<HTMLElement | SVGElement>("[data-edge]")?.dataset.edge;
		const hit = edgeKey ? scene?.edges.find((item) => item.key === edgeKey && item.insert) : undefined;
		const snapped = hit ?? nearestEdge(at);
		if (snapped?.insert) return { insert: snapped.insert, edge: snapped.key, at };
		const nodeKey = element?.closest<HTMLElement>("[data-node]")?.dataset.node;
		const step = nodeKey ? nodes.get(nodeKey)?.step : undefined;
		const next = step ? after(step) : null;
		if (nodeKey && next) return { insert: next, node: nodeKey, at };
		const pool = element?.closest<HTMLElement>("[data-pool]")?.dataset.pool;
		const end = pool ? laneEnd(pool) : null;
		if (pool && end) return { insert: end, pool, at };
		return { insert: null, at };
	}

	function followCursor(event: PointerEvent) {
		if (!staged) return;
		const target = dropTarget(event.clientX, event.clientY, staged.item.trigger);
		staged = { ...staged, x: event.clientX, y: event.clientY, target };
		hoveredEdge = target?.edge ?? null;
	}

	function placeStaged(event: PointerEvent) {
		if (!staged) return;
		event.preventDefault();
		event.stopPropagation();
		if (event.button !== 0) return unstage();
		const { item } = staged;
		const target = dropTarget(event.clientX, event.clientY, item.trigger);
		unstage();
		if (!target) return;
		if (item.trigger) return placeTrigger(item, target.at);
		if (!target.insert) return;
		edit({ op: "insert", block: target.insert.block, index: target.insert.index, lua: item.lua });
		selected = `step|${target.insert.block}/statements/${target.insert.index}`;
	}

	function placeTrigger(item: PaletteItem, at: Point) {
		const index = rootEnd;
		edit({ op: "insert", block: "", index, lua: item.lua });
		const parent = pools.get(poolKey("plugin"));
		const position = { x: Math.max(0, at.x - (parent?.x ?? 0)), y: Math.max(0, at.y - (parent?.y ?? 0)) };
		session.flowPositions = { ...session.flowPositions, [poolKey(`/statements/${index}`)]: position };
	}

	function edgeAt(clientX: number, clientY: number): SceneEdge | null {
		const key = document.elementFromPoint(clientX, clientY)?.closest<HTMLElement | SVGElement>("[data-edge]")?.dataset.edge;
		return scene?.edges.find((item) => item.key === key) ?? null;
	}

	function beginDrag(event: PointerEvent, key: string) {
		if (event.button !== 0) return;
		event.stopPropagation();
		const target = nodes.get(key) ?? pools.get(key);
		if (!target) return;
		drag = { key, startX: event.clientX, startY: event.clientY, origin: { x: target.x, y: target.y }, moved: false, pointer: nodes.get(key)?.step?.pointer ?? null };
		window.addEventListener("pointermove", moveDrag);
		window.addEventListener("pointerup", endDrag, { once: true });
	}

	function moveDrag(event: PointerEvent) {
		if (!drag) return;
		const dx = (event.clientX - drag.startX) / zoom;
		const dy = (event.clientY - drag.startY) / zoom;
		if (!drag.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
		drag.moved = true;
		live = { x: drag.origin.x + dx, y: drag.origin.y + dy };
		const hovered = drag.pointer ? edgeAt(event.clientX, event.clientY) : null;
		hoveredEdge = hovered?.insert && hovered.from !== drag.key && hovered.to !== drag.key ? hovered.key : null;
	}

	function endDrag() {
		window.removeEventListener("pointermove", moveDrag);
		const finished = drag;
		const point = live;
		const target = scene?.edges.find((item) => item.key === hoveredEdge);
		drag = null;
		live = null;
		hoveredEdge = null;
		if (!finished) return;
		if (!finished.moved) {
			selected = finished.key;
			return;
		}
		if (finished.pointer && target?.insert) {
			edit({ op: "move", pointer: finished.pointer, block: target.insert.block, index: target.insert.index });
			selected = null;
			return;
		}
		if (point && base) session.flowPositions = { ...session.flowPositions, [finished.key]: relativeTo(base, finished.key, point.x, point.y) };
	}

	function connect(event: PointerEvent, node: SceneNode) {
		event.stopPropagation();
		event.preventDefault();
		const step = node.step;
		if (!step) return;
		const from = { x: node.x + node.w, y: node.y + node.h / 2 };
		wire = { from, to: from };
		const move = (moved: PointerEvent) => {
			if (wire) wire = { ...wire, to: stagePoint(moved.clientX, moved.clientY) };
		};
		const up = (released: PointerEvent) => {
			window.removeEventListener("pointermove", move);
			const travelled = wire ? Math.hypot(wire.to.x - wire.from.x, wire.to.y - wire.from.y) : 0;
			wire = null;
			const match = step.pointer.match(/^(.*)\/statements\/(\d+)$/);
			if (!match) return;
			const after = { block: match[1], index: Number(match[2]) + 1 };
			const targetKey = document.elementFromPoint(released.clientX, released.clientY)?.closest<HTMLElement>("[data-node]")?.dataset.node;
			const target = targetKey ? nodes.get(targetKey)?.step : undefined;
			if (target && target.pointer !== step.pointer && !after.block.startsWith(`${target.pointer}/`)) {
				edit({ op: "move", pointer: target.pointer, block: after.block, index: after.index });
			} else if (!target && travelled > 24) {
				openMenu(released.clientX, released.clientY, { group: null, triggers: false, insert: after });
			}
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up, { once: true });
	}

	function dropOnEdge(event: DragEvent, item: SceneEdge) {
		const lua = event.dataTransfer?.getData("application/x-astral-step");
		if (!lua || !item.insert) return;
		event.preventDefault();
		menu = null;
		edit({ op: "insert", block: item.insert.block, index: item.insert.index, lua });
	}

	function slot(pointer: string): Insertion | null {
		const match = pointer.match(/^(.*)\/statements\/(\d+)$/);
		return match ? { block: match[1], index: Number(match[2]) } : null;
	}

	function copy(code: string) {
		clipboard = code;
		void navigator.clipboard?.writeText(code).catch(() => undefined);
	}

	async function clipboardCode(): Promise<string | null> {
		if (clipboard) return clipboard;
		try {
			const text = await navigator.clipboard.readText();
			return text.trim() ? text : null;
		} catch {
			return null;
		}
	}

	async function pasteAt(target: Insertion) {
		const code = await clipboardCode();
		if (!code) return;
		edit({ op: "insert", block: target.block, index: target.index, lua: code });
		selected = `step|${target.block}/statements/${target.index}`;
	}

	function removeStep(step: Step) {
		edit({ op: "remove", pointer: step.pointer });
		selected = null;
	}

	function duplicate(code: string, pointer: string) {
		const place = slot(pointer);
		if (!place) return;
		edit({ op: "insert", block: place.block, index: place.index + 1, lua: code });
	}

	function after(step: Step): Insertion | null {
		const place = slot(step.pointer);
		return place && { block: place.block, index: place.index + 1 };
	}

	function showContext(event: MouseEvent, actions: Action[]) {
		event.preventDefault();
		event.stopPropagation();
		menu = null;
		const point = rootPoint(event.clientX, event.clientY);
		const box = root?.getBoundingClientRect();
		const height = actions.length * 32 + 12;
		context = { x: Math.max(8, Math.min(point.x, (box?.width ?? 400) - 228)), y: Math.max(8, Math.min(point.y, (box?.height ?? 400) - height)), actions };
	}

	function stepActions(step: Step, key: string): Action[] {
		const next = after(step);
		return [
			{ label: "Edit", run: () => (selected = key) },
			null,
			{ label: "Copy", shortcut: "⌘C", run: () => copy(step.code) },
			{ label: "Cut", shortcut: "⌘X", run: () => (copy(step.code), removeStep(step)) },
			{ label: "Duplicate", shortcut: "⌘D", run: () => duplicate(step.code, step.pointer) },
			...(next ? [{ label: "Paste after", shortcut: "⌘V", run: () => void pasteAt(next) }] : []),
			null,
			{ label: "Delete", shortcut: "⌫", danger: true, run: () => removeStep(step) },
		];
	}

	function poolActions(key: string, lane: Lane): Action[] {
		const removable = lane.kind !== "setup";
		return [
			{ label: "Edit", run: () => (selected = key) },
			null,
			{ label: "Copy", run: () => copy(lane.code) },
			...(removable ? [{ label: "Duplicate", run: () => duplicate(lane.code, lane.pointer) }] : []),
			...(removable ? [null, { label: "Delete", danger: true, run: () => edit({ op: "remove", pointer: lane.pointer }) }] : []),
		];
	}

	function edgeActions(item: SceneEdge, event: MouseEvent): Action[] {
		const actions: Action[] = [];
		const insert = item.insert;
		if (insert) {
			actions.push({ label: "Add a step here", run: () => openMenu(event.clientX, event.clientY, { group: null, triggers: false, insert }) });
			actions.push({ label: "Paste here", run: () => void pasteAt(insert) });
		}
		const router = nodes.get(item.from)?.step;
		if (item.label === "Otherwise" && !insert && router) actions.push({ label: "Add an Otherwise path", run: () => edit({ op: "otherwise", pointer: router.pointer }) });
		return actions;
	}

	function canvasActions(event: MouseEvent): Action[] {
		const target = { block: "", index: rootEnd };
		return [
			{ label: "Add a trigger", run: () => openMenu(event.clientX, event.clientY, { group: null, triggers: true, insert: null }) },
			{ label: "Add a step", run: () => openMenu(event.clientX, event.clientY, { group: null, triggers: false, insert: target }) },
			{ label: "Paste", run: () => void pasteAt(target) },
			null,
			{ label: "Format", run: () => (session.flowPositions = {}) },
		];
	}

	function contextFor(event: MouseEvent) {
		const element = event.target instanceof Element ? event.target : null;
		const nodeKey = element?.closest<HTMLElement>("[data-node]")?.dataset.node;
		const step = nodeKey ? nodes.get(nodeKey)?.step : undefined;
		if (nodeKey && step) return showContext(event, stepActions(step, nodeKey));
		const edgeKey = element?.closest<HTMLElement | SVGElement>("[data-edge]")?.dataset.edge;
		const item = edgeKey ? scene?.edges.find((edge) => edge.key === edgeKey) : undefined;
		const edgeMenu = item ? edgeActions(item, event) : [];
		if (edgeMenu.length) return showContext(event, edgeMenu);
		const poolKey = element?.closest<HTMLElement>("[data-pool]")?.dataset.pool;
		const lane = poolKey ? pools.get(poolKey)?.lane : undefined;
		if (poolKey && lane) return showContext(event, poolActions(poolKey, lane));
		showContext(event, canvasActions(event));
	}

	function beginPan(event: PointerEvent) {
		if (event.button !== 0 && event.button !== 1) return;
		if (event.button === 0 && event.target instanceof Element && event.target.closest("[data-node], [data-edge], .flow-pool-head, button, .flow-error")) return;
		const view = viewport;
		if (!view) return;
		event.preventDefault();
		selected = null;
		context = null;
		const startX = event.clientX;
		const startY = event.clientY;
		const left = view.scrollLeft;
		const top = view.scrollTop;
		panning = true;
		const move = (moved: PointerEvent) => {
			view.scrollLeft = left - (moved.clientX - startX);
			view.scrollTop = top - (moved.clientY - startY);
		};
		const up = () => {
			panning = false;
			window.removeEventListener("pointermove", move);
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up, { once: true });
	}

	function keydown(event: KeyboardEvent) {
		if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLSelectElement) return;
		if (event.target instanceof HTMLElement && event.target.isContentEditable) return;
		const command = event.metaKey || event.ctrlKey;
		const key = event.key.toLowerCase();
		if ((event.key === "Delete" || event.key === "Backspace") && selectedStep) {
			event.preventDefault();
			removeStep(selectedStep);
		} else if (command && key === "c" && selectedStep && !window.getSelection()?.toString()) {
			event.preventDefault();
			copy(selectedStep.code);
		} else if (command && key === "x" && selectedStep) {
			event.preventDefault();
			copy(selectedStep.code);
			removeStep(selectedStep);
		} else if (command && key === "d" && selectedStep) {
			event.preventDefault();
			duplicate(selectedStep.code, selectedStep.pointer);
		} else if (command && key === "v" && selectedStep) {
			event.preventDefault();
			const next = after(selectedStep);
			if (next) void pasteAt(next);
		} else if (event.key === "Escape") {
			if (staged) unstage();
			selected = null;
			context = null;
		}
	}

	function wheel(event: WheelEvent) {
		if (!event.ctrlKey && !event.metaKey) return;
		event.preventDefault();
		zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom * (event.deltaY < 0 ? 1.1 : 0.9)));
	}

	function anchor(node: SceneNode, side: "left" | "right" | "bottom"): Point {
		if (side === "bottom") return { x: node.x + node.w / 2, y: node.y + node.h };
		return { x: side === "left" ? node.x : node.x + node.w, y: node.y + node.h / 2 };
	}

	function geometry(item: SceneEdge): { path: string; label: Point; plus: Point } | null {
		const source = nodes.get(item.from);
		if (!source) return null;
		if (item.kind === "attach") {
			const pool = pools.get(item.to);
			if (!pool) return null;
			const start = anchor(source, "bottom");
			const end = { x: pool.x + 28, y: pool.y };
			return { path: `M ${start.x} ${start.y} V ${(start.y + end.y) / 2} H ${end.x} V ${end.y}`, label: start, plus: start };
		}
		const target = nodes.get(item.to);
		if (!target) return null;
		if (item.below !== undefined) {
			const down = anchor(source, "bottom");
			const up = anchor(target, "bottom");
			const level = source.y + source.h / 2 + item.below;
			return {
				path: `M ${down.x} ${down.y} V ${level - 8} Q ${down.x} ${level} ${down.x + 8} ${level} H ${up.x - 8} Q ${up.x} ${level} ${up.x} ${level - 8} V ${up.y}`,
				label: { x: down.x + 12, y: level - 6 },
				plus: { x: (down.x + up.x) / 2, y: level },
			};
		}
		const start = anchor(source, "right");
		const end = anchor(target, "left");
		const fromGateway = source.kind === "router";
		const mid = fromGateway ? start.x + Math.min(24, Math.max(12, (end.x - start.x) / 3)) : end.x - Math.min(24, Math.max(12, (end.x - start.x) / 3));
		if (Math.abs(start.y - end.y) < 1) {
			return { path: `M ${start.x} ${start.y} H ${end.x}`, label: { x: start.x + 6, y: start.y - 8 }, plus: { x: (start.x + end.x) / 2, y: start.y } };
		}
		if (end.x <= start.x + 8) {
			const lift = Math.max(start.y, end.y) + 40;
			return { path: `M ${start.x} ${start.y} H ${start.x + 16} V ${lift} H ${end.x - 16} V ${end.y} H ${end.x}`, label: { x: start.x + 20, y: lift - 6 }, plus: { x: (start.x + end.x) / 2, y: lift } };
		}
		const turn = Math.sign(end.y - start.y) * 8;
		const path = `M ${start.x} ${start.y} H ${mid - 8} Q ${mid} ${start.y} ${mid} ${start.y + turn} V ${end.y - turn} Q ${mid} ${end.y} ${mid + 8} ${end.y} H ${end.x}`;
		const segment = fromGateway ? { from: mid, to: end.x, y: end.y } : { from: start.x, to: mid, y: start.y };
		return { path, label: { x: (fromGateway ? mid : start.x) + 8, y: (fromGateway ? end.y : start.y) - 8 }, plus: { x: (segment.from + segment.to) / 2, y: segment.y } };
	}

	const groupNames = $derived(session.ready ? flowPalette().map((group) => group.name) : []);
</script>

<svelte:window onkeydown={keydown} />
<div class="flow" bind:this={root}>
	<div class="flow-toolbar" role="toolbar" aria-label="Flow tools">
		<button class="flow-tool primary" type="button" onclick={(event) => openMenu(event.clientX, event.clientY + 16, { group: null, triggers: true, insert: null })}>+ Trigger</button>
		<button class="flow-tool" type="button" onclick={(event) => openMenu(event.clientX, event.clientY + 16, { group: null, triggers: false, insert: null })}>+ Step</button>
		<span class="flow-tool-divider"></span>
		{#each groupNames as name (name)}
			<button class="flow-tool" type="button" style:--category={categoryColor(name)} onclick={(event) => openMenu(event.clientX, event.clientY + 16, { group: name, triggers: false, insert: null })}>
				<span class="flow-tool-dot"></span>{name}
			</button>
		{/each}
		<span class="flow-tool-spacer"></span>
		<button class="flow-tool" type="button" title="Zoom out" onclick={() => (zoom = Math.max(MIN_ZOOM, zoom - 0.1))}>−</button>
		<button class="flow-tool" type="button" title="Reset zoom" onclick={() => (zoom = 1)}>{Math.round(zoom * 100)}%</button>
		<button class="flow-tool" type="button" title="Zoom in" onclick={() => (zoom = Math.min(MAX_ZOOM, zoom + 0.1))}>+</button>
		<button class="flow-tool" type="button" title="Line every step up again" onclick={() => (session.flowPositions = {})}>Format</button>
	</div>
	<div class="flow-viewport" class:panning class:placing={staged} bind:this={viewport} onwheel={wheel} onpointerdown={beginPan} oncontextmenu={contextFor} role="presentation">
		{#if read && "error" in read}<p class="flow-error">The code has a mistake, so the flow can't be drawn yet: {read.error}. Fix it in the Code tab.</p>{/if}
		{#if failure}<p class="flow-error">{failure}</p>{/if}
		{#if scene}
			<div class="flow-world" style:width="{scene.width * zoom + STAGE_PAD * 2}px" style:height="{scene.height * zoom + STAGE_PAD * 2}px">
				<div class="flow-stage" class:dragging={drag?.moved} style:transform="translate({STAGE_PAD}px, {STAGE_PAD}px) scale({zoom})">
					{#each scene.pools as pool (pool.key)}
						<section
							class="flow-pool {pool.kind}"
							data-pool={pool.key}
							class:root={pool.depth === 0}
							class:selected={selected === pool.key}
							class:drop-target={staged?.target?.pool === pool.key}
							class:moving={drag?.moved && drag.key === pool.key}
							style:left="{pool.x}px"
							style:top="{pool.y}px"
							style:width="{pool.w}px"
							style:height="{pool.h}px"
						>
							<header class="flow-pool-head" role="presentation" onpointerdown={(event) => beginDrag(event, pool.key)}>
								<span class="flow-pool-title">{pool.title}</span>
								{#if pool.subtitle}<span class="flow-pool-subtitle">{pool.subtitle}</span>{/if}
							</header>
						</section>
					{/each}
					<svg class="flow-edges" width={scene.width + 200} height={scene.height + 200} aria-hidden="true">
						<defs>
							<marker id="flow-arrowhead" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" /></marker>
						</defs>
						{#each scene.edges as item (item.key)}
							{@const shape = geometry(item)}
							{#if shape}
								<g class="flow-edge {item.kind}" class:hovered={hoveredEdge === item.key}>
									<path class="flow-edge-line" d={shape.path} marker-end={item.kind === "sequence" ? "url(#flow-arrowhead)" : undefined} />
									<path
										class="flow-edge-hit"
										role="presentation"
										d={shape.path}
										data-edge={item.key}
										ondragover={(event) => item.insert && event.preventDefault()}
										ondrop={(event) => dropOnEdge(event, item)}
									/>
									{#if item.label}<text class="flow-edge-label" x={shape.label.x} y={shape.label.y}>{item.label}</text>{/if}
								</g>
							{/if}
						{/each}
						{#if wire}
							<path class="flow-wire" d="M {wire.from.x} {wire.from.y} C {wire.from.x + 60} {wire.from.y}, {wire.to.x - 60} {wire.to.y}, {wire.to.x} {wire.to.y}" />
						{/if}
					</svg>
					{#each scene.edges as item (item.key)}
						{@const shape = item.insert ? geometry(item) : null}
						{#if shape && item.insert}
							{@const insert = item.insert}
							<button
								class="flow-edge-plus"
								class:hovered={hoveredEdge === item.key}
								data-edge={item.key}
								type="button"
								title="Add a step here"
								style:left="{shape.plus.x}px"
								style:top="{shape.plus.y}px"
								onpointerdown={(event) => event.stopPropagation()}
								onclick={(event) => openMenu(event.clientX, event.clientY, { group: null, triggers: false, insert })}>+</button
							>
						{/if}
					{/each}
					{#each scene.nodes as node (node.key)}
						<div
							class="flow-node {node.kind}"
							class:selected={selected === node.key}
							class:drop-target={staged?.target?.node === node.key}
							class:moving={drag?.moved && drag.key === node.key}
							data-node={node.key}
							role="button"
							tabindex="0"
							title={node.kind === "start" ? "Start" : node.kind === "end" ? "End" : node.kind === "join" ? "Paths join" : node.step?.title}
							style:left="{node.x}px"
							style:top="{node.y}px"
							style:width="{node.w}px"
							style:height="{node.h}px"
							style:--category={node.step ? categoryColor(node.step.category) : undefined}
							onpointerdown={(event) => beginDrag(event, node.key)}
							onkeydown={(event) => event.key === "Enter" && (selected = node.key)}
						>
							{#if node.kind === "step" && node.step}
								<span class="flow-node-category">{node.step.category}</span>
								<span class="flow-node-title">{node.step.title}</span>
								{#if node.step.summary}<span class="flow-node-summary">{node.step.summary}</span>{/if}
								<span class="flow-handle" role="presentation" title="Drag onto a step to run it next, or into space to add one" onpointerdown={(event) => connect(event, node)}></span>
							{:else if node.kind === "router"}
								<span class="flow-gateway-mark">×</span>
							{:else if node.kind === "join"}
								<span class="flow-gateway-mark">+</span>
							{/if}
						</div>
					{/each}
				</div>
			</div>
		{/if}
	</div>
	{#if selectedStep || selectedLane}
		<div class="flow-drawer" role="region" aria-label="Properties">
			<button class="flow-drawer-close" type="button" title="Close" onclick={() => (selected = null)}>×</button>
			<Inspector step={selectedStep} lane={selectedLane} {edit} close={() => (selected = null)} />
		</div>
	{/if}
	{#if context}
		<div class="flow-menu-backdrop" role="presentation" onpointerdown={() => (context = null)} oncontextmenu={(event) => (event.preventDefault(), (context = null))}></div>
		<div class="flow-context" role="menu" style:left="{context.x}px" style:top="{context.y}px">
			{#each context.actions as action, index (index)}
				{#if action}
					<button
						class="flow-context-item"
						class:danger={action.danger}
						type="button"
						role="menuitem"
						onclick={() => {
							const run = action.run;
							context = null;
							run();
						}}><span>{action.label}</span>{#if action.shortcut}<kbd>{action.shortcut}</kbd>{/if}</button
					>
				{:else}
					<hr class="flow-context-divider" />
				{/if}
			{/each}
		</div>
	{/if}
	{#if staged}
		<div
			class="flow-ghost"
			class:ready={staged.item.trigger ? Boolean(staged.target) : Boolean(staged.target?.insert)}
			style:left="{staged.x}px"
			style:top="{staged.y}px"
			aria-hidden="true"
		>
			<span class="flow-ghost-title">{staged.item.title}</span>
			<span class="flow-ghost-hint">
				{#if staged.item.trigger}Click to place the trigger{:else if staged.target?.edge}Insert here{:else if staged.target?.node}Add after this step{:else if staged.target?.pool}Add to the end of this flow{:else}Drop on a connection, a step or a flow{/if}
			</span>
		</div>
	{/if}
	{#if menu}
		<PickMenu x={menu.x} y={menu.y} group={menu.group} triggers={menu.triggers} {pick} close={() => (menu = null)} />
	{/if}
</div>
