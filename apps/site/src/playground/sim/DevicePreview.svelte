<script lang="ts">
	import { phoenixPreview, type PhoenixNode, type PreviewKind } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";

	let { kind, spec, label }: { kind: PreviewKind; spec: unknown; label: string } = $props();

	let node = $state<PhoenixNode | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		const request = JSON.stringify(spec);
		failure = null;
		phoenixPreview(kind, JSON.parse(request))
			.then((built) => (node = built))
			.catch((error: Error) => (failure = error.message));
	});
</script>

<figure class="device-preview device-preview-{kind}">
	<figcaption class="console-muted">{label}</figcaption>
	{#if failure}<div class="console-muted">Could not draw it: {failure}</div>
	{:else if node}<div class="device-frame"><PhoenixView {node} /></div>
	{:else}<div class="console-muted">Loading the device renderer…</div>{/if}
</figure>
