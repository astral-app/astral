<script lang="ts">
	import type { Snippet } from "svelte";

	let { class: extra = "", children, element = $bindable() }: { class?: string; children: Snippet; element?: HTMLElement } = $props();
</script>

<section class="glass-panel {extra}" bind:this={element}>
	{@render children()}
</section>
