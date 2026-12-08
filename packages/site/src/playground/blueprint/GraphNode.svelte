<script lang="ts" module>
	export type PinSide = "in" | "out";
	export type PinOffsets = Record<string, { x: number; y: number }>;

	export function pinKey(side: PinSide, pin: string): string {
		return `${side}:${pin}`;
	}
</script>

<script lang="ts">
	import Control from "./Control.svelte";
	import type { GraphNode, Pin, Spec } from "./engine.ts";

	let {
		node,
		spec,
		linked,
		selected,
		select,
		drag,
		wire,
		change,
		remove,
		measured,
	}: {
		node: GraphNode;
		spec: Spec;
		linked: Set<string>;
		selected: boolean;
		select: () => void;
		drag: (event: PointerEvent) => void;
		wire: (event: PointerEvent, side: PinSide, pin: Pin) => void;
		change: (name: string, value: unknown) => void;
		remove: () => void;
		measured: (offsets: PinOffsets) => void;
	} = $props();

	function offsetWithin(element: HTMLElement, ancestor: HTMLElement) {
		let x = element.offsetWidth / 2;
		let y = element.offsetHeight / 2;
		let current: HTMLElement | null = element;
		while (current && current !== ancestor) {
			x += current.offsetLeft;
			y += current.offsetTop;
			current = current.offsetParent as HTMLElement | null;
		}
		return { x, y };
	}

	function measure(box: HTMLElement) {
		const report = () => {
			const offsets: PinOffsets = {};
			for (const dot of box.querySelectorAll<HTMLElement>(".pin-dot")) offsets[`${dot.dataset.side}:${dot.dataset.pin}`] = offsetWithin(dot, box);
			measured(offsets);
		};
		const observer = new ResizeObserver(report);
		observer.observe(box);
		report();
		return () => observer.disconnect();
	}
</script>

{#snippet pinRow(pin: Pin, side: PinSide)}
	{@const connected = linked.has(pinKey(side, pin.name))}
	<div class="graph-pin graph-pin-{side}">
		{#if side === "out"}<span class="graph-pin-label">{pin.label}</span>{/if}
		<span
			class="pin-dot pin-{pin.kind}"
			class:connected
			data-node={node.id}
			data-side={side}
			data-pin={pin.name}
			data-kind={pin.kind}
			role="button"
			tabindex="-1"
			aria-label="{pin.label || pin.name} pin"
			onpointerdown={(event) => wire(event, side, pin)}
		></span>
		{#if side === "in"}
			{#if pin.label}<span class="graph-pin-label">{pin.label}</span>{/if}
			{#if pin.control && !connected}
				<Control control={pin.control} value={node.values[pin.name]} label={pin.label || pin.name} change={(value) => change(pin.name, value)} />
			{/if}
		{/if}
	</div>
{/snippet}

<div
	class="graph-node role-{spec.role}"
	class:selected
	style:transform="translate({node.x}px, {node.y}px)"
	style:--node={spec.color}
	onpointerdown={select}
	role="group"
	aria-label={spec.title}
	{@attach measure}
>
	<div class="graph-node-title" onpointerdown={drag} role="presentation">
		<span>{spec.title}</span>
		{#if spec.role !== "root"}
			<button class="graph-node-remove" type="button" title="Remove node" onpointerdown={(event) => event.stopPropagation()} onclick={remove}>×</button>
		{/if}
	</div>
	{#if spec.note}<div class="graph-note">{spec.note}</div>{/if}
	{#if spec.fields.length > 0}
		<div class="graph-fields">
			{#each spec.fields as field (field.name)}
				<label class="graph-field">
					<span>{field.label}</span>
					<Control control={field.control} value={node.values[field.name]} label={field.label} change={(value) => change(field.name, value)} />
				</label>
			{/each}
		</div>
	{/if}
	<div class="graph-pins">
		<div class="graph-pins-in">
			{#each spec.inputs as pin (pin.name)}{@render pinRow(pin, "in")}{/each}
		</div>
		<div class="graph-pins-out">
			{#each spec.outputs as pin (pin.name)}{@render pinRow(pin, "out")}{/each}
		</div>
	</div>
</div>
