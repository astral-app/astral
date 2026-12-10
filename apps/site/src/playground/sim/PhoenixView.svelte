<script lang="ts">
	import type { PhoenixNode } from "../engine/preview.ts";
	import LottieView from "./LottieView.svelte";
	import PhoenixView from "./PhoenixView.svelte";
	import RiveView from "./RiveView.svelte";
	import { iconTint, isHidden, isIcon, isPicture, isText, pictureSource, spans, styleOf, visibleChildren } from "./phoenix-style.ts";

	let { node }: { node: PhoenixNode } = $props();

	function stickToEnd(element: HTMLElement, enabled: boolean) {
		const pin = () => enabled && (element.scrollTop = element.scrollHeight);
		const observer = new ResizeObserver(pin);
		for (const child of element.children) observer.observe(child);
		observer.observe(element);
		pin();
		return { update: (next: boolean) => ((enabled = next), pin()), destroy: () => observer.disconnect() };
	}
</script>

{#if isHidden(node)}{:else if isText(node)}
	<span class="phoenix-text" style={styleOf(node)}>
		{#each spans(node) as span, index (index)}
			{#if span.image}<img class="phoenix-emoji" src={span.image} alt="" />{:else}<span
					style:color={span.color}
					style:font-weight={span.bold ? "700" : undefined}
					style:font-family={span.monospace ? "var(--mono)" : undefined}
					style:background={span.background}>{span.text}</span
				>{/if}
		{/each}
	</span>
{:else if node.kind === "lottie"}
	<LottieView src={pictureSource(node)} loop={node.props.loop !== false} style={styleOf(node)} />
{:else if node.kind === "rive"}
	<RiveView props={node.props} style={styleOf(node)} />
{:else if node.kind === "player" && pictureSource(node)}
	<video class="phoenix-player" src={pictureSource(node)} style={styleOf(node)} autoplay loop={node.props.loop !== false} playsinline muted={node.props.muted !== false}></video>
{:else if isIcon(node)}
	<div class="phoenix-icon" class:phoenix-icon-missing={!pictureSource(node)} style={styleOf(node)} style:--icon-tint={iconTint(node)} style:--icon-source={pictureSource(node) ? `url("${pictureSource(node)}")` : undefined}></div>
{:else if isPicture(node) && pictureSource(node)}
	<img class="phoenix-picture" style={styleOf(node)} src={pictureSource(node)} alt="" />
{:else if isPicture(node)}
	<div class="phoenix-picture phoenix-picture-hidden" style={styleOf(node)}></div>
{:else}
	<div class="phoenix-{node.kind}" class:phoenix-paging={node.props.paging === true} class:phoenix-page-sheet={node.props.presentation === "pageSheet"} class:phoenix-fit-sheet={node.kind === "sheet" && node.props.fit === true} style:--scrim={typeof node.props.scrimColor === "string" ? node.props.scrimColor : undefined} style={styleOf(node)} use:stickToEnd={node.props.stickToEnd === true}>
		{#each visibleChildren(node) as child, index (index)}<PhoenixView node={child} />{/each}
	</div>
{/if}

<style>
	:global(.phoenix-stack > *),
	:global(.phoenix-navigator > *) {
		grid-area: 1 / 1;
	}

	:global(.phoenix-paging) {
		container-type: inline-size;
	}

	:global(.phoenix-paging > * > *) {
		flex: 0 0 100cqw;
		width: 100cqw;
	}

	:global(.phoenix-page-sheet) {
		margin-top: 62px;
		height: calc(100% - 62px) !important;
		border-radius: 38px 38px 0 0;
		overflow: hidden;
	}

	:global(.phoenix-sheet) {
		margin-top: 116px;
		height: calc(100% - 116px);
		overflow: hidden;
		animation: phoenix-sheet-in 0.42s cubic-bezier(0.2, 0.9, 0.25, 1) both;
	}

	:global(.phoenix-fit-sheet) {
		align-self: end;
		justify-self: stretch;
		width: 100% !important;
		height: auto !important;
		max-height: calc(100% - 116px);
		margin-top: 0;
		box-shadow: 0 0 0 100vmax var(--scrim, rgba(0, 0, 0, 0.6));
	}

	:global(.phoenix-page-sheet) {
		animation: phoenix-sheet-in 0.45s cubic-bezier(0.2, 0.9, 0.25, 1) both;
	}

	@keyframes -global-phoenix-sheet-in {
		from {
			translate: 0 100%;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.phoenix-sheet),
		:global(.phoenix-page-sheet) {
			animation: none;
		}
	}

	:global(.phoenix-list),
	:global(.phoenix-scroll),
	:global(.phoenix-hscroll) {
		scrollbar-width: none;
	}

	.phoenix-icon {
		flex: none;
		background-color: var(--icon-tint, #abacb2);
		mask: var(--icon-source) center / contain no-repeat;
	}

	.phoenix-icon-missing {
		mask: none;
		border-radius: 30%;
		scale: 0.6;
		opacity: 0.5;
	}
</style>
