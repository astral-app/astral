<script lang="ts">
	import type { Snippet } from "svelte";

	let { title, detail, open, mark }: { title: string; detail?: string; open?: () => void; mark?: Snippet } = $props();
</script>

<div class="settings-row nav" onclick={() => open?.()} role="presentation">
	{@render mark?.()}
	<div class="settings-row-text"><div class="settings-row-title">{title}</div></div>
	<span class="row-chevron">{detail ? `${detail} ›` : "›"}</span>
</div>
