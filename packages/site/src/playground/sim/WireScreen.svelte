<script lang="ts">
	import { wireReplay, type WireReplay } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";

	let dump = $state("");
	let name = $state("");
	let through = $state(1);
	let replay = $state<WireReplay | null>(null);
	let failure = $state<string | null>(null);

	async function open(event: Event) {
		const file = (event.currentTarget as HTMLInputElement).files?.[0];
		if (!file) return;
		name = file.name;
		dump = await file.text();
		through = 1;
	}

	$effect(() => {
		if (!dump) return;
		failure = null;
		wireReplay(dump, through)
			.then((result) => {
				replay = result;
				if (through === 1 && result.batches > 1) through = result.batches;
			})
			.catch((error: Error) => (failure = error.message));
	});
</script>

<div class="wire-screen">
	<p class="console-muted">
		Open a <code>wire.jsonl</code> from <code>cargo astral vphone capture</code> or <code>cargo astral wire-dump</code> to see the screen Discord drew, batch by batch. Message text and image addresses arrive redacted, and views a UI-thread worklet animates draw without their background, since the wire never carries that state.
	</p>
	<div class="wire-controls">
		<label class="wire-open">Open dump<input type="file" accept=".jsonl,application/json" onchange={open} hidden /></label>
		{#if replay}
			<span class="console-muted">{name}</span>
			<input type="range" min="1" max={replay.batches} bind:value={through} aria-label="Batch" />
			<span class="console-muted">batch {through} of {replay.batches}</span>
		{/if}
	</div>
	{#if failure}<div class="console-muted">Could not replay it: {failure}</div>
	{:else if replay?.tree}<div class="wire-phone"><PhoenixView node={replay.tree} /></div>
	{:else if replay}<div class="console-empty">These batches never set a root view.</div>{/if}
</div>
