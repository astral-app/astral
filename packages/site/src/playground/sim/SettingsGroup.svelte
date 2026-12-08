<script lang="ts">
	import type { Snippet } from "svelte";

	let { title, children }: { title?: string; children: Snippet } = $props();
</script>

<div class="settings-group">
	{#if title}<div class="settings-group-title">{title}</div>{/if}
	<div class="settings-card">{@render children()}</div>
</div>
