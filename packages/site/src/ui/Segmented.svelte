<script lang="ts" generics="T extends string">
	import { glass } from "@surdeddd/liquidglass/svelte";
	import { BAR, THUMB } from "./glass.ts";

	type Item = { value: T; label: string; count?: number; alert?: boolean };

	let { items, value, select, label, size = "regular" }: { items: Item[]; value: T; select: (value: T) => void; label: string; size?: "regular" | "small" } = $props();

	let buttons = $state<Record<string, HTMLButtonElement>>({});
	const active = $derived(buttons[value]);
	const thumb = $derived(active ? { left: active.offsetLeft, width: active.offsetWidth } : undefined);
</script>

<div class="segmented {size}" role="tablist" aria-label={label} {@attach glass(BAR)}>
	{#if thumb}
		<span class="segmented-track" style:transform="translateX({thumb.left}px)" style:width="{thumb.width}px"><span class="segmented-thumb" {@attach glass(THUMB)}></span></span>
	{/if}
	{#each items as item (item.value)}
		<button
			type="button"
			role="tab"
			aria-selected={item.value === value}
			class:active={item.value === value}
			class:alert={item.alert}
			bind:this={buttons[item.value]}
			onclick={() => select(item.value)}
		>
			{item.label}{#if item.count}<span class="segmented-count">{item.count}</span>{/if}
		</button>
	{/each}
</div>
