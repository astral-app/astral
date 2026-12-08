<script lang="ts">
	import type { Snippet } from "svelte";

	let { title, help, children }: { title: string; help?: string; children: Snippet } = $props();
</script>

<section class="builder-section">
	<h3>{title}</h3>
	{#if help}<p class="builder-help">{help}</p>{/if}
	{@render children()}
</section>
