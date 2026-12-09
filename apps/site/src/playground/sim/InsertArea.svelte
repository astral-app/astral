<script lang="ts">
	import Inserts from "./Inserts.svelte";
	import type { Context, Insert } from "./report.ts";

	let { entries, ctx, extra, message }: { entries: Insert[]; ctx: Context; extra: string; message?: string } = $props();
</script>

<div class={extra}>
	{#each entries as entry (entry.index)}
		<Inserts specs={entry.nodes} press={(action, value) => ctx.push({ kind: "insert", index: entry.index, selector: entry.selector, message, action, value })} />
	{/each}
</div>
