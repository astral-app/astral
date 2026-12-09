<script lang="ts">
	import type { Snippet } from "svelte";
	import type { HTMLButtonAttributes } from "svelte/elements";

	let { tone = "plain", children, ...rest }: HTMLButtonAttributes & { tone?: "plain" | "primary" | "danger"; children: Snippet } = $props();
</script>

<button type="button" class="glass-button {tone}" {...rest}>
	{@render children()}
</button>
