<script lang="ts">
	import { tick } from "svelte";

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

	const PRESS_DELAY_MS = 70;
	const DECELERATION = 0.995;
	const MIN_FLING = 0.02;
	const VELOCITY_SMOOTHING = 0.8;
	const FLING_WINDOW_MS = 80;
	const MAX_FLING = 4;

	type Motion = "push" | "pop" | "sheet";
	type Press = {
		x: number;
		y: number;
		timer: number;
		highlight: number;
		target: EventTarget | null;
		scroller: HTMLElement | null;
		axis: "x" | "y" | null;
		lastX: number;
		lastY: number;
		lastTime: number;
		velocity: number;
		dragging: boolean;
	};

	let screen = $state<CapturedScreen | null>(null);
	let device = $state<HTMLElement>();
	let press: Press | null = null;
	let pressed: Element | null = null;
	let fling = 0;
	let motion: Motion | null = null;

	function scrollable(element: Element | null, axis: "x" | "y"): HTMLElement | null {
		while (element && element !== device) {
			if (element instanceof HTMLElement) {
				const style = getComputedStyle(element);
				const overflow = axis === "y" ? style.overflowY : style.overflowX;
				const room = axis === "y" ? element.scrollHeight - element.clientHeight : element.scrollWidth - element.clientWidth;
				if (/auto|scroll/.test(overflow) && room > 1) return element;
			}
			element = element.parentElement;
		}
		return null;
	}

	function scrollerAt(x: number, y: number, axis: "x" | "y"): HTMLElement | null {
		for (const hit of document.elementsFromPoint(x, y)) {
			if (!device?.contains(hit) || hit === device) continue;
			const found = scrollable(hit, axis);
			if (found) return found;
		}
		return null;
	}

	function highlight(element: Element | null) {
		pressed?.classList.remove("real-pressed");
		pressed = element;
		pressed?.classList.add("real-pressed");
	}

	function release() {
		if (!press) return;
		window.clearTimeout(press.timer);
		window.clearTimeout(press.highlight);
		highlight(null);
	}

	function glide(scroller: HTMLElement, axis: "x" | "y", velocity: number) {
		let speed = Math.max(-MAX_FLING, Math.min(MAX_FLING, velocity));
		let previous = performance.now();
		const step = (now: number) => {
			const elapsed = now - previous;
			previous = now;
			speed *= DECELERATION ** elapsed;
			if (Math.abs(speed) < MIN_FLING) return;
			if (axis === "y") scroller.scrollTop -= speed * elapsed;
			else scroller.scrollLeft -= speed * elapsed;
			fling = requestAnimationFrame(step);
		};
		fling = requestAnimationFrame(step);
	}

	function devicePoint(event: PointerEvent): { x: number; y: number } {
		const bounds = device?.getBoundingClientRect();
		return { x: (event.clientX - (bounds?.left ?? 0)) / scale, y: (event.clientY - (bounds?.top ?? 0)) / scale };
	}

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

	function follow(kind: Transition["kind"], target: EventTarget | null) {
		if (!navigate || !(target instanceof Node)) return;
		const transition = (screen?.flow ?? []).find((candidate) => candidate.from === through && candidate.kind === kind && targetAt(candidate.x, candidate.y)?.contains(target));
		if (!transition) return;
		motion = kind === "long" ? "sheet" : transition.to < transition.from ? "pop" : "push";
		navigate(transition.to);
	}

	function pointerDown(event: PointerEvent) {
		cancelAnimationFrame(fling);
		const target = event.target;
		const point = devicePoint(event);
		const timer = window.setTimeout(() => {
			release();
			press = null;
			follow("long", target);
		}, LONG_PRESS_MS);
		const highlightTimer = window.setTimeout(() => highlight(targetAt(point.x, point.y)), PRESS_DELAY_MS);
		press = { x: event.clientX, y: event.clientY, timer, highlight: highlightTimer, target, scroller: null, axis: null, lastX: event.clientX, lastY: event.clientY, lastTime: event.timeStamp, velocity: 0, dragging: false };
		if (event.isTrusted) device?.setPointerCapture(event.pointerId);
	}

	function pointerMove(event: PointerEvent) {
		if (!press) return;
		if (!press.dragging) {
			const dx = event.clientX - press.x;
			const dy = event.clientY - press.y;
			if (Math.hypot(dx, dy) <= MAX_TAP_TRAVEL) return;
			release();
			press.dragging = true;
			press.axis = Math.abs(dy) >= Math.abs(dx) ? "y" : "x";
			press.scroller = scrollerAt(press.x, press.y, press.axis);
		}
		const axis = press.axis ?? "y";
		const delta = (axis === "y" ? event.clientY - press.lastY : event.clientX - press.lastX) / scale;
		const elapsed = Math.max(1, event.timeStamp - press.lastTime);
		press.velocity = press.velocity * (1 - VELOCITY_SMOOTHING) + (delta / elapsed) * VELOCITY_SMOOTHING;
		if (press.scroller) {
			if (axis === "y") press.scroller.scrollTop -= delta;
			else press.scroller.scrollLeft -= delta;
		}
		press.lastX = event.clientX;
		press.lastY = event.clientY;
		press.lastTime = event.timeStamp;
	}

	function pointerUp(event: PointerEvent) {
		if (!press) return;
		release();
		const ended = press;
		press = null;
		if (ended.dragging) {
			if (ended.scroller && ended.axis && event.timeStamp - ended.lastTime < FLING_WINDOW_MS) glide(ended.scroller, ended.axis, ended.velocity);
			return;
		}
		follow("tap", ended.target);
	}

	function pointerCancel() {
		release();
		press = null;
	}

	function show(next: PhoenixNode | null) {
		const kind = motion;
		motion = null;
		const swap = () => {
			tree = next;
			return tick();
		};
		const element = device;
		if (!kind || !element || !("startViewTransition" in document) || matchMedia("(prefers-reduced-motion: reduce)").matches) {
			void swap();
			return;
		}
		document.documentElement.dataset.realMotion = kind;
		const transition = document.startViewTransition(swap);
		void transition.finished.finally(() => delete document.documentElement.dataset.realMotion);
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
				if (revision > 0) await seedDiscord(request.name, loaded);
				return screenRender(request.name, loaded, request);
			})
			.then((result) => {
				if (request.name === name && request.through === through && request.theme === theme && request.emoji === emoji) show(result.tree);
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
			onpointermove={pointerMove}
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
		touch-action: none;
		user-select: none;
		view-transition-name: real-screen;
		transform-origin: top left;
		font-family: -apple-system, "SF Pro Text", system-ui, sans-serif;
	}

	.real-screen-device > :global(*) {
		grid-area: 1 / 1;
	}

	.real-screen-device :global(.real-pressed) {
		filter: brightness(1.35);
		transition: filter 0.08s ease-out;
	}

	:global(::view-transition-old(real-screen)),
	:global(::view-transition-new(real-screen)) {
		animation-duration: 0.38s;
		animation-timing-function: cubic-bezier(0.2, 0.9, 0.25, 1);
		animation-fill-mode: both;
	}

	:global([data-real-motion="push"]::view-transition-new(real-screen)) {
		animation-name: real-enter-right;
	}

	:global([data-real-motion="push"]::view-transition-old(real-screen)) {
		animation-name: real-leave-left;
	}

	:global([data-real-motion="pop"]::view-transition-new(real-screen)) {
		animation-name: real-enter-left;
	}

	:global([data-real-motion="pop"]::view-transition-old(real-screen)) {
		animation-name: real-leave-right;
	}

	:global([data-real-motion="sheet"]::view-transition-old(real-screen)),
	:global([data-real-motion="sheet"]::view-transition-new(real-screen)) {
		animation-duration: 0.2s;
	}

	@keyframes -global-real-enter-right {
		from {
			translate: 100% 0;
		}
	}

	@keyframes -global-real-leave-left {
		to {
			translate: -30% 0;
			filter: brightness(0.7);
		}
	}

	@keyframes -global-real-enter-left {
		from {
			translate: -30% 0;
			filter: brightness(0.7);
		}
	}

	@keyframes -global-real-leave-right {
		to {
			translate: 100% 0;
		}
	}

	.real-screen-failure {
		margin: auto;
		padding: 16px;
		color: var(--text-muted, #949ba4);
		font-size: 13px;
		text-align: center;
	}
</style>
