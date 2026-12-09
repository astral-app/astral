<script lang="ts">
	let { src, loop = true, style = "" }: { src: string; loop?: boolean; style?: string } = $props();

	let host = $state<HTMLDivElement>();

	$effect(() => {
		const target = host;
		if (!target || !src) return;
		let animation: { destroy(): void } | undefined;
		let cancelled = false;
		import("lottie-web/build/player/lottie_light.js")
			.then(({ default: lottie }) => {
				if (cancelled) return;
				animation = lottie.loadAnimation({ container: target, renderer: "svg", loop, autoplay: true, path: src, rendererSettings: { preserveAspectRatio: "xMidYMid slice" } });
			})
			.catch((error: Error) => console.error(`Failed to load the Lottie animation ${src}:`, error));
		return () => {
			cancelled = true;
			animation?.destroy();
		};
	});
</script>

<div class="phoenix-lottie" {style} bind:this={host}></div>

<style>
	.phoenix-lottie {
		pointer-events: none;
		z-index: -1;
	}

	:global(*:has(> .phoenix-lottie)) {
		isolation: isolate;
	}

	.phoenix-lottie :global(svg) {
		width: 100% !important;
		height: 100% !important;
	}
</style>
