<script lang="ts">
	import { capturedScreen, screenRender, type PhoenixNode } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";

	function layers(node: PhoenixNode): PhoenixNode[] {
		const filled = node.children.length > 1 && node.children.every((child) => child.props.height === "fill" && child.props.absolute !== true);
		return node.kind === "view" && filled ? node.children.flatMap(layers) : [node];
	}

	let { name, through, theme = "", emoji = "" }: { name: string; through: number; theme?: string; emoji?: string } = $props();

	const DEVICE_WIDTH = 393;
	const DEVICE_HEIGHT = 852;

	let tree = $state<PhoenixNode | null>(null);
	let width = $state(DEVICE_WIDTH);
	const scale = $derived(width / DEVICE_WIDTH);
	let failure = $state<string | null>(null);

	$effect(() => {
		const request = { name, through, theme, emoji };
		failure = null;
		capturedScreen(request.name)
			.then((screen) => screenRender(screen, request))
			.then((result) => {
				if (request.name === name && request.through === through && request.theme === theme && request.emoji === emoji) tree = result.tree;
			})
			.catch((error: Error) => (failure = error.message));
	});
</script>

<div class="real-screen" bind:clientWidth={width}>
	{#if failure}
		<p class="real-screen-failure">{failure}</p>
	{:else if tree}
		<div class="real-screen-device" style:width="{DEVICE_WIDTH}px" style:height="{DEVICE_HEIGHT}px" style:scale={String(scale)}>
			{#each layers(tree) as layer, index (index)}<PhoenixView node={layer} />{/each}
		</div>
	{/if}
</div>

<style>
	.real-screen {
		position: absolute;
		inset: 0;
		overflow: hidden;
		background: #000;
	}

	.real-screen-device {
		display: grid;
		transform-origin: top left;
		font-family: -apple-system, "SF Pro Text", system-ui, sans-serif;
	}

	.real-screen-device > :global(*) {
		grid-area: 1 / 1;
	}

	.real-screen-failure {
		margin: auto;
		padding: 16px;
		color: var(--text-muted, #949ba4);
		font-size: 13px;
		text-align: center;
	}
</style>
