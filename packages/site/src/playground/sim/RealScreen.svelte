<script lang="ts">
	import { capturedScreen, screenRender, seedDiscord, type CapturedScreen, type PhoenixNode, type Transition } from "../engine/preview.ts";
	import PhoenixView from "./PhoenixView.svelte";

	function layers(node: PhoenixNode): PhoenixNode[] {
		const filled = node.children.length > 1 && node.children.every((child) => child.props.height === "fill" && child.props.absolute !== true);
		return node.kind === "view" && filled ? node.children.flatMap(layers) : [node];
	}

	let {
		name,
		through,
		theme = "",
		emoji = "",
		navigate,
		revision = 0,
	}: { name: string; through: number; theme?: string; emoji?: string; navigate?: (cut: number) => void; revision?: number } = $props();

	const DEVICE_WIDTH = 393;
	const DEVICE_HEIGHT = 852;
	const MIN_TARGET = 30;
	const LONG_PRESS_MS = 450;
	const MAX_TAP_TRAVEL = 8;

	let screen = $state<CapturedScreen | null>(null);
	let device = $state<HTMLElement>();
	let press: { x: number; y: number; timer: number; target: EventTarget | null } | null = null;

	function targetAt(x: number, y: number): Element | null {
		if (!device) return null;
		const bounds = device.getBoundingClientRect();
		const hits = document.elementsFromPoint(bounds.left + x * scale, bounds.top + y * scale);
		let element: Element | null = hits.find((hit) => device?.contains(hit) && hit !== device) ?? null;
		while (element && element !== device) {
			const rect = element.getBoundingClientRect();
			if (rect.width / scale >= MIN_TARGET && rect.height / scale >= MIN_TARGET) return element;
			element = element.parentElement;
		}
		return null;
	}

	function follow(kind: Transition["kind"], pressed: EventTarget | null) {
		if (!navigate || !(pressed instanceof Node)) return;
		const transition = (screen?.flow ?? []).find((candidate) => candidate.from === through && candidate.kind === kind && targetAt(candidate.x, candidate.y)?.contains(pressed));
		if (transition) navigate(transition.to);
	}

	function pointerDown(event: PointerEvent) {
		const target = event.target;
		const timer = window.setTimeout(() => {
			press = null;
			follow("long", target);
		}, LONG_PRESS_MS);
		press = { x: event.clientX, y: event.clientY, timer, target };
	}

	function pointerUp(event: PointerEvent) {
		if (!press) return;
		window.clearTimeout(press.timer);
		const travel = Math.hypot(event.clientX - press.x, event.clientY - press.y);
		const target = press.target;
		press = null;
		if (travel <= MAX_TAP_TRAVEL) follow("tap", target);
	}

	function pointerCancel() {
		if (press) window.clearTimeout(press.timer);
		press = null;
	}

	let tree = $state<PhoenixNode | null>(null);
	let width = $state(DEVICE_WIDTH);
	const scale = $derived(width / DEVICE_WIDTH);
	let failure = $state<string | null>(null);

	$effect(() => {
		const request = { name, through, theme, emoji };
		void revision;
		failure = null;
		capturedScreen(request.name)
			.then(async (loaded) => {
				screen = loaded;
				if (revision > 0) await seedDiscord(request.name, loaded, request.through);
				return screenRender(loaded, request);
			})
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
		<div
			class="real-screen-device"
			bind:this={device}
			style:width="{DEVICE_WIDTH}px"
			style:height="{DEVICE_HEIGHT}px"
			style:scale={String(scale)}
			onpointerdown={pointerDown}
			onpointerup={pointerUp}
			onpointercancel={pointerCancel}
			oncontextmenu={(event) => event.preventDefault()}
			role="presentation"
		>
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
