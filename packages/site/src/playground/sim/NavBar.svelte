<script lang="ts">
	import type { Snippet } from "svelte";

	let { title, back, trailing, children }: { title?: string; back?: () => void; trailing?: Snippet; children?: Snippet } = $props();
</script>

<div class="nav-bar">
	<button class="nav-back" type="button" onclick={() => back?.()}>{back ? "‹" : ""}</button>
	<div class="nav-title">
		{#if children}{@render children()}{:else}{title}{/if}
	</div>
	{#if trailing}{@render trailing()}{:else}<div class="nav-spacer"></div>{/if}
</div>
