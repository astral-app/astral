<script lang="ts">
	import type { Session } from "../session.svelte.ts";
	import "./flow.css";
	import BranchRow from "./BranchRow.svelte";
	import Inspector from "./Inspector.svelte";
	import Palette from "./Palette.svelte";
	import { applyEdits, categoryColor, readFlow, type Branch, type Edit, type Flow, type Lane, type PaletteItem, type Step } from "./engine.ts";
	import type { Wiring } from "./wiring.ts";

	let { session }: { session: Session } = $props();

	const LANE_PREFIX = "lane:";

	let selected = $state<string | null>(null);
	let adding = $state<{ block: string; index: number; triggers: boolean } | null>(null);
	let failure = $state<string | null>(null);
	let carried = $state<string | null>(null);
	let wire = $state<{ x1: number; y1: number; x2: number; y2: number } | null>(null);
	let canvas = $state<HTMLDivElement>();

	function canvasPoint(x: number, y: number) {
		const box = canvas?.getBoundingClientRect();
		return { x: x - (box?.left ?? 0) + (canvas?.scrollLeft ?? 0), y: y - (box?.top ?? 0) + (canvas?.scrollTop ?? 0) };
	}

	function finishWire(step: Step, block: string, released: PointerEvent, travelled: number) {
		const target = document.elementFromPoint(released.clientX, released.clientY)?.closest<HTMLElement>("[data-step]")?.dataset.step;
		if (target && target !== step.pointer && !block.startsWith(`${target}/`)) {
			edit({ op: "move", pointer: target, block, index: step.index + 1 });
			selected = null;
		} else if (!target && travelled > 24) adding = { block, index: step.index + 1, triggers: false };
	}

	function connect(step: Step, block: string, event: PointerEvent) {
		event.preventDefault();
		const handle = (event.currentTarget as HTMLElement).getBoundingClientRect();
		const start = canvasPoint(handle.left + handle.width / 2, handle.top + handle.height / 2);
		wire = { x1: start.x, y1: start.y, x2: start.x, y2: start.y };
		const move = (moved: PointerEvent) => {
			const point = canvasPoint(moved.clientX, moved.clientY);
			if (wire) wire = { ...wire, x2: point.x, y2: point.y };
		};
		const up = (released: PointerEvent) => {
			window.removeEventListener("pointermove", move);
			window.removeEventListener("pointerup", up);
			const travelled = wire ? Math.hypot(wire.x2 - wire.x1, wire.y2 - wire.y1) : 0;
			wire = null;
			finishWire(step, block, released, travelled);
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up);
	}

	const wiring: Wiring = {
		add: (block, index) => (adding = { block, index, triggers: false }),
		connect,
		carry: (pointer) => (carried = pointer || null),
		land: (block, index) => {
			const pointer = carried;
			carried = null;
			if (pointer) edit({ op: "move", pointer, block, index });
		},
		get carried() {
			return carried;
		},
	};

	const read = $derived.by((): { flow: Flow } | { error: string } | null => {
		if (!session.ready) return null;
		try {
			return { flow: readFlow(session.source) };
		} catch (error) {
			return { error: error instanceof Error ? error.message : String(error) };
		}
	});
	const flow = $derived(read && "flow" in read ? read.flow : null);

	function findStep(branches: Branch[], pointer: string): Step | null {
		for (const branch of branches) {
			for (const step of branch.steps) {
				if (step.pointer === pointer) return step;
				const inner = findStep(step.branches, pointer);
				if (inner) return inner;
			}
		}
		return null;
	}

	const selectedLane = $derived<Lane | null>(selected?.startsWith(LANE_PREFIX) ? (flow?.lanes.find((lane) => LANE_PREFIX + lane.pointer === selected) ?? null) : null);
	const selectedStep = $derived<Step | null>(selected && !selected.startsWith(LANE_PREFIX) && flow ? findStep(flow.lanes.flatMap((lane) => lane.branches), selected) : null);

	function edit(...edits: Edit[]) {
		try {
			const next = applyEdits(session.source, edits);
			failure = null;
			if (next !== session.source) session.replaceSource(next);
		} catch (error) {
			failure = error instanceof Error ? error.message : String(error);
		}
	}

	function pick(item: PaletteItem) {
		if (!adding) return;
		const target = adding;
		adding = null;
		edit({ op: "insert", block: target.block, index: target.index, lua: item.lua });
		selected = target.block === "" && target.triggers ? null : `${target.block}/statements/${target.index}`;
	}

	const rootEnd = $derived(flow?.lanes[0]?.branches[0]?.end ?? 0);
</script>

<div class="flow">
	<div class="flow-canvas" bind:this={canvas}>
		{#if read && "error" in read}
			<p class="flow-error">The code has a mistake, so the flow can't be drawn yet: {read.error}. Fix it in the Code tab.</p>
		{/if}
		{#if failure}<p class="flow-error">{failure}</p>{/if}
		{#each flow?.lanes ?? [] as lane (lane.pointer + lane.title)}
			<section class="flow-lane" class:selected={selected === LANE_PREFIX + lane.pointer} style:--category={categoryColor(lane.category)}>
				<button class="flow-lane-head" type="button" onclick={() => (selected = LANE_PREFIX + lane.pointer)}>
					<span class="flow-start"></span>
					<span class="flow-lane-title">{lane.title}</span>
					{#if lane.saved_as}<span class="flow-inputs">kept as {lane.saved_as}</span>{/if}
				</button>
				<div class="flow-lane-body">
					{#each lane.branches as branch (branch.block)}
						<BranchRow {branch} {selected} select={(pointer) => (selected = pointer)} {wiring} />
					{/each}
				</div>
			</section>
		{/each}
		{#if flow}
			<button class="flow-add-trigger" type="button" onclick={() => (adding = { block: "", index: rootEnd, triggers: true })}>+ Add a trigger</button>
		{/if}
		{#if wire}
			{@const bend = Math.max(40, Math.abs(wire.x2 - wire.x1) / 2)}
			<svg class="flow-wire" aria-hidden="true">
				<path d={`M ${wire.x1} ${wire.y1} C ${wire.x1 + bend} ${wire.y1}, ${wire.x2 - bend} ${wire.y2}, ${wire.x2} ${wire.y2}`} />
				<circle cx={wire.x2} cy={wire.y2} r="5" />
			</svg>
		{/if}
	</div>
	<aside class="flow-inspector">
		{#if selectedStep || selectedLane}
			<Inspector step={selectedStep} lane={selectedLane} {edit} close={() => (selected = null)} />
		{:else}
			<div class="flow-inspector-empty">
				<h3>Build without code</h3>
				<p>Each row is something that happens: it starts on the left and runs step by step to the right.</p>
				<p>Press <strong>+</strong> on an arrow to add a step. Drag the dot on a step's right edge onto another step to run that one next, or into empty space to choose what comes next. Drag a step onto any arrow to move it there.</p>
				<p>Everything here is the same plugin as the Code tab.</p>
			</div>
		{/if}
	</aside>
	{#if adding}<Palette triggers={adding.triggers} {pick} close={() => (adding = null)} />{/if}
</div>
