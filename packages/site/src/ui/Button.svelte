<script lang="ts">
	import { glass } from "@surdeddd/liquidglass/svelte";
	import type { Snippet } from "svelte";
	import type { HTMLButtonAttributes } from "svelte/elements";
	import { CONTROL } from "./glass.ts";

	let { tone = "plain", children, ...rest }: HTMLButtonAttributes & { tone?: "plain" | "primary" | "danger"; children: Snippet } = $props();
</script>

<button type="button" class="glass-button {tone}" {...rest} {@attach glass(tone === "primary" ? { ...CONTROL, tint: "#5865f2", tintOpacity: 0.55 } : CONTROL)}>
	{@render children()}
</button>
