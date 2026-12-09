<script lang="ts">
	import { categoryColor, flowPalette, type PaletteItem } from "./engine.ts";

	let { triggers, pick, close }: { triggers: boolean; pick: (item: PaletteItem) => void; close: () => void } = $props();

	let query = $state("");
	let custom = $state<string | null>(null);

	const groups = $derived(
		flowPalette()
			.map((group) => ({
				name: group.name,
				items: group.items.filter((item) => (!triggers || item.trigger) && `${item.title} ${item.description}`.toLowerCase().includes(query.trim().toLowerCase())),
			}))
			.filter((group) => group.items.length > 0),
	);

	function choose(item: PaletteItem) {
		if (item.custom) custom = "";
		else pick(item);
	}
</script>

<div class="flow-palette-backdrop" role="presentation" onclick={close}></div>
<div class="flow-palette" role="dialog" aria-label={triggers ? "Add a trigger" : "Add a step"}>
	<header>
		<strong>{triggers ? "When should this run?" : "What should happen?"}</strong>
		<button class="flow-link" type="button" onclick={close}>Close</button>
	</header>
	{#if custom !== null}
		<textarea class="flow-code-area" placeholder="Write one or more Lua lines" bind:value={custom}></textarea>
		<div class="flow-actions">
			<button class="glass-button small" type="button" onclick={() => (custom = null)}>Back</button>
			<button class="glass-button small primary" type="button" disabled={!custom?.trim()} onclick={() => custom && pick({ title: "Lua", description: "", lua: custom, trigger: false, custom: true })}>Add</button>
		</div>
	{:else}
		<input class="flow-search" type="search" placeholder="Search, for example toast, setting or timer" bind:value={query} {@attach (element) => element.focus()} />
		<div class="flow-palette-list">
			{#each groups as group (group.name)}
				<h4 style:color={categoryColor(group.name)}>{group.name}</h4>
				{#each group.items as item (item.title + item.lua)}
					<button class="flow-palette-item" type="button" onclick={() => choose(item)}>
						<span>{item.title}</span>
						{#if item.description}<small>{item.description}</small>{/if}
					</button>
				{/each}
			{/each}
		</div>
	{/if}
</div>
