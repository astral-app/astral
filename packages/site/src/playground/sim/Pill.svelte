<script lang="ts">
	import Icon from "./Icon.svelte";
	import { css, list, type DecorationSpec } from "./report.ts";

	let { spec }: { spec: DecorationSpec } = $props();

	const shape = $derived(spec.shape ?? "pill");
	const colors = $derived(list(spec.colors).map((color) => css(color)));
	const background = $derived(colors.length > 1 ? `linear-gradient(90deg, ${colors.join(", ")})` : css(colors[0] ?? spec.color, "var(--blurple)"));
</script>

<span
	class="deco deco-{shape}"
	class:sheen={spec.sheen}
	style:background={shape === "text" ? undefined : background}
	style:color={shape === "text" ? css(spec.text_color ?? spec.color, "var(--blurple)") : css(spec.text_color, "#fff")}
>
	{#if spec.icon}<Icon name={spec.icon} size={12} color={spec.tint ?? spec.text_color} />{/if}{spec.text ?? ""}
</span>
