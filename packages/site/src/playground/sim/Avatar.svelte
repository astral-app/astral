<script lang="ts">
	import type { Snippet } from "svelte";
	import { hue, initials, type User } from "./report.ts";

	let { user, size = 40, extra = "", children }: { user?: User; size?: number; extra?: string; children?: Snippet } = $props();
</script>

<div
	class="avatar {extra}"
	style:width="{size}px"
	style:height="{size}px"
	style:font-size="{Math.round(size * 0.42)}px"
	style:background="hsl({hue(user?.id ?? '')}, 55%, 52%)"
>
	{initials(user?.global_name || user?.username)}
	{@render children?.()}
</div>
