<script lang="ts">
	import { categoryColor, flowPalette, type PaletteItem } from "./engine.ts";

	let {
		x,
		y,
		group = null,
		triggers = false,
		pick,
		close,
	}: { x: number; y: number; group?: string | null; triggers?: boolean; pick: (item: PaletteItem) => void; close: () => void } = $props();

	let query = $state("");
	let custom = $state<string | null>(null);

	const groups = $derived(
		flowPalette()
			.filter((entry) => group === null || entry.name === group)
			.map((entry) => ({
				name: entry.name,
				items: entry.items.filter((item) => item.trigger === triggers && `${item.title} ${item.description}`.toLowerCase().includes(query.trim().toLowerCase())),
			}))
			.filter((entry) => entry.items.length > 0),
	);

	function choose(item: PaletteItem) {
		if (item.custom) custom = "";
		else pick(item);
	}

	function keydown(event: KeyboardEvent) {
		if (event.key === "Escape") close();
	}
</script>

<svelte:window onkeydown={keydown} />
<div class="flow-menu-backdrop" role="presentation" onpointerdown={close}></div>
<div class="flow-menu" role="dialog" aria-label={triggers ? "Add a trigger" : "Add a step"} style:left="{x}px" style:top="{y}px">
	{#if custom !== null}
		<textarea class="flow-code-area" placeholder="Write one or more Lua lines" bind:value={custom} {@attach (element) => element.focus()}></textarea>
		<div class="flow-actions">
			<button class="glass-button small" type="button" onclick={() => (custom = null)}>Back</button>
			<button class="glass-button small primary" type="button" disabled={!custom?.trim()} onclick={() => custom && pick({ title: "Lua", description: "", lua: custom, trigger: false, custom: true })}>Add</button>
		</div>
	{:else}
		<input class="flow-search" type="search" placeholder={triggers ? "Search triggers" : "Search steps"} bind:value={query} {@attach (element) => element.focus()} />
		<div class="flow-menu-list">
			{#each groups as entry (entry.name)}
				{#if group === null}<h4 style:color={categoryColor(entry.name)}>{entry.name}</h4>{/if}
				{#each entry.items as item (item.title + item.lua)}
					<button
						class="flow-menu-item"
						type="button"
						draggable="true"
						ondragstart={(event) => event.dataTransfer?.setData("application/x-astral-step", item.lua)}
						onclick={() => choose(item)}
					>
						<span>{item.title}</span>
						{#if item.description}<small>{item.description}</small>{/if}
					</button>
				{/each}
			{:else}
				<p class="flow-note">Nothing matches.</p>
			{/each}
		</div>
	{/if}
</div>
