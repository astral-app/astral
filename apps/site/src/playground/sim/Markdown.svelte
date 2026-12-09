<script lang="ts">
	import { tokens } from "./markdown.ts";
	import type { World } from "./report.ts";

	let { text, world, extra = "", color, align }: { text?: string; world?: World; extra?: string; color?: string; align?: string } = $props();
</script>

<div class="content {extra}" data-color={color} style:text-align={align}>
	{#each tokens(text, world) as token, index (index)}{#if token.kind === "strong"}<strong>{token.text}</strong>{:else if token.kind === "underline"}<u>{token.text}</u>{:else if token.kind === "code"}<code>{token.text}</code>{:else if token.kind === "mention"}<span class="mention">{token.text}</span>{:else if token.kind === "emphasis"}<em>{token.text}</em>{:else}{token.text}{/if}{/each}
</div>
