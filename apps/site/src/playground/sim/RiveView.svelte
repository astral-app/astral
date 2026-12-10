<script lang="ts">
	import riveWasm from "@rive-app/canvas/rive.wasm?url";

	type RiveProps = { src?: unknown; fit?: unknown; alignment?: unknown; artboard?: unknown; stateMachine?: unknown; autoplay?: unknown };

	let { props, style = "" }: { props: RiveProps; style?: string } = $props();

	let canvas = $state<HTMLCanvasElement>();
	const source = $derived(riveSource(props.src));

	function riveSource(value: unknown): string | undefined {
		if (typeof value !== "string") return undefined;
		const name = value.replace(/^res:\/\//, "");
		return /^rive_[a-z0-9_]+$/.test(name) ? `/discord-rive/${name}.riv` : undefined;
	}

	function text(value: unknown): string | undefined {
		return typeof value === "string" && value.length > 0 ? value : undefined;
	}

	$effect(() => {
		const target = canvas;
		const src = source;
		if (!target || !src) return;
		let instance: import("@rive-app/canvas").Rive | undefined;
		let cancelled = false;
		import("@rive-app/canvas")
			.then(({ Rive, Layout, RuntimeLoader }) => {
				if (cancelled) return;
				RuntimeLoader.setWasmUrl(riveWasm);
				RuntimeLoader.setWasmFallbackUrl(null);
				instance = new Rive({
					src,
					canvas: target,
					artboard: text(props.artboard),
					stateMachines: text(props.stateMachine),
					autoplay: props.autoplay !== false,
					layout: new Layout({ fit: text(props.fit) as never, alignment: text(props.alignment) as never }),
					onLoad: () => instance?.resizeDrawingSurfaceToCanvas(),
					onLoadError: (error) => console.error(`Failed to load the Rive animation ${src}:`, error)
				});
			})
			.catch((error: Error) => console.error(`Failed to load the Rive runtime for ${src}:`, error));
		return () => {
			cancelled = true;
			instance?.cleanup();
		};
	});
</script>

{#if source}
	<canvas class="phoenix-rive" {style} bind:this={canvas}></canvas>
{:else}
	<div class="insert-placeholder" {style}>rive</div>
{/if}

<style>
	.phoenix-rive {
		display: block;
		pointer-events: none;
	}
</style>
