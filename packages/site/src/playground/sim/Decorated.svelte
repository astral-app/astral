<script lang="ts">
	import type { Snippet } from "svelte";
	import Pill from "./Pill.svelte";
	import { list, type DecorationSpec } from "./report.ts";

	let { specs, children }: { specs?: DecorationSpec[]; children: Snippet } = $props();
</script>

<span class="decorated">
	{#each list(specs).filter((spec) => !spec.trailing) as spec, index (index)}<Pill {spec} />{/each}{@render children()}{#each list(specs).filter((spec) => spec.trailing) as spec, index (index)}<Pill {spec} />{/each}
</span>
