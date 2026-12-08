<script lang="ts">
	import SheetItem from "./SheetItem.svelte";
	import { list, type SheetEntry, type World } from "./report.ts";

	let { entry, world, act, dismiss }: { entry: SheetEntry; world?: World; act: (action: string, value?: unknown) => void; dismiss: () => void } = $props();

	const spec = $derived(entry.spec ?? {});
	const areas = $derived((["header", "items", "footer"] as const).map((key) => ({ key, items: list(spec[key]) })).filter((area) => area.items.length > 0));
</script>

<div class="backdrop" onclick={(event) => event.target === event.currentTarget && spec.dismissable !== false && dismiss()} role="presentation">
	<div class="sheet" class:expanded={spec.expanded} class:compact={spec.compact}>
		{#if spec.grabber !== false}<div class="grabber"></div>{/if}
		{#if spec.title}<div class="sheet-title">{spec.title}</div>{/if}
		{#each areas as area (area.key)}
			<div class="sheet-{area.key}">
				{#each area.items as item, index (index)}<SheetItem {item} {act} {world} />{/each}
			</div>
		{/each}
	</div>
</div>
