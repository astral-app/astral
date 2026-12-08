<script lang="ts">
	import { iconSource } from "./icons.svelte.ts";
	import { css, type Color } from "./report.ts";

	let { name, size = 18, color }: { name?: string; size?: number; color?: Color } = $props();

	const value = $derived(String(name ?? ""));
	const source = $derived(iconSource(value));
</script>

{#if source}
	<img class="icon-image" src={source} alt="" style:width="{size}px" style:height="{size}px" />
{:else}
	<span class="icon-glyph" title={value.replace(/^res:\/\//, "")} style:width="{size}px" style:height="{size}px" style:color={css(color, "currentColor")}></span>
{/if}
