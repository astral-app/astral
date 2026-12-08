<script lang="ts">
	import type { Snippet } from "svelte";

	let { label, children }: { label: string; children: Snippet } = $props();
</script>

<label class="builder-field"><span class="builder-label">{label}</span>{@render children()}</label>
