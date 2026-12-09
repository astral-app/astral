<script lang="ts">
	import type { PhoenixNode } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";
	import { isPicture, isText, pictureSource, spans, styleOf } from "./phoenix-style.ts";

	let { node }: { node: PhoenixNode } = $props();
</script>

{#if isText(node)}
	<span class="phoenix-text" style={styleOf(node)}>
		{#each spans(node) as span, index (index)}
			{#if span.image}<img class="phoenix-emoji" src={span.image} alt="" />{:else}<span
					style:color={span.color}
					style:font-weight={span.bold ? "700" : undefined}
					style:font-family={span.monospace ? "var(--mono)" : undefined}
					style:background={span.background}>{span.text}</span
				>{/if}
		{/each}
	</span>
{:else if isPicture(node) && pictureSource(node)}
	<img class="phoenix-picture" style={styleOf(node)} src={pictureSource(node)} alt="" />
{:else if isPicture(node)}
	<div class="phoenix-picture phoenix-picture-hidden" style={styleOf(node)}></div>
{:else}
	<div class="phoenix-{node.kind}" style={styleOf(node)}>
		{#each node.children as child, index (index)}<PhoenixView node={child} />{/each}
	</div>
{/if}
