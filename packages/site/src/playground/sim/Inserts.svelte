<script lang="ts">
	import Insert from "./Insert.svelte";
	import { placed, viewStyle, type Press } from "./insert.ts";
	import type { InsertSpec } from "./report.ts";

	let { specs, press }: { specs?: InsertSpec[]; press: Press } = $props();
</script>

{#each placed(specs) as item, index (index)}
	{#if item.kind === "single"}
		<Insert spec={item.spec} {press} />
	{:else if item.frame}
		<div class="insert-view" style={viewStyle(item.frame, Boolean(item.frame.row))}>
			<div class="insert-view" style={viewStyle(item.style, Boolean(item.style.row))}>
				{#each item.members as member, position (position)}<Insert spec={member} {press} />{/each}
			</div>
		</div>
	{:else}
		<div class="insert-view" style={viewStyle(item.style, Boolean(item.style.row))}>
			{#each item.members as member, position (position)}<Insert spec={member} {press} />{/each}
		</div>
	{/if}
{/each}
