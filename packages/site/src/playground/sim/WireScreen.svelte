<script lang="ts">
	import { wireDiff, wireReplay, type WireDiff, type WireReplay } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";

	let dump = $state("");
	let name = $state("");
	let through = $state(1);
	let replay = $state<WireReplay | null>(null);
	let failure = $state<string | null>(null);
	let compare = $state<"none" | "previous" | "file">("none");
	let other = $state("");
	let otherName = $state("");
	let diff = $state<WireDiff | null>(null);

	async function openOther(event: Event) {
		const file = (event.currentTarget as HTMLInputElement).files?.[0];
		if (!file) return;
		otherName = file.name;
		other = await file.text();
		compare = "file";
	}

	function shown(value: unknown): string {
		return value === undefined || value === null ? "unset" : JSON.stringify(value);
	}

	$effect(() => {
		diff = null;
		if (!dump || compare === "none") return;
		const request = compare === "previous" ? wireDiff(dump, Math.max(1, through - 1), dump, through) : other ? wireDiff(dump, through, other, Number.MAX_SAFE_INTEGER) : null;
		request?.then((result) => (diff = result)).catch((error: Error) => (failure = error.message));
	});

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
			<select bind:value={compare} aria-label="Compare">
				<option value="none">No diff</option>
				<option value="previous">Diff with the previous batch</option>
				<option value="file" disabled={!other}>Diff with {otherName || "another dump"}</option>
			</select>
			<label class="wire-open">Open dump to compare<input type="file" accept=".jsonl,application/json" onchange={openOther} hidden /></label>
		{/if}
	</div>
	{#if diff}
		<ul class="wire-diff">
			{#each diff.differences as difference, index (index)}
				<li class="wire-diff-{difference.change}">
					{#if difference.change === "prop"}~ {difference.path} <b>{difference.name}</b> {shown(difference.before)} → {shown(difference.after)}
					{:else}{difference.change === "added" ? "+" : "−"} {difference.path} ({difference.nodes} nodes){/if}
				</li>
			{:else}<li class="console-empty">No differences.</li>{/each}
			{#if diff.truncated}<li class="console-muted">Showing the first 500.</li>{/if}
		</ul>
	{/if}
	{#if failure}<div class="console-muted">Could not replay it: {failure}</div>
	{:else if replay?.tree}<div class="wire-phone"><PhoenixView node={replay.tree} /></div>
	{:else if replay}<div class="console-empty">These batches never set a root view.</div>{/if}
</div>
