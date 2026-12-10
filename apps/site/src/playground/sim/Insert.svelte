<script lang="ts">
	import Icon from "./Icon.svelte";
	import Inserts from "./Inserts.svelte";
	import LottieView from "./LottieView.svelte";
	import RiveView from "./RiveView.svelte";
	import { leafOf, textStyle, viewStyle, type Press } from "./insert.ts";
	import { css, list, type InsertSpec } from "./report.ts";

	let { spec, press }: { spec: InsertSpec; press: Press } = $props();

	const leaf = $derived(leafOf(spec));
	const steps = $derived(spec.steps ?? 100);

	function activate(event: MouseEvent) {
		if (!spec.action) return;
		event.stopPropagation();
		press(spec.action);
	}
</script>

{#if leaf === "text"}
	<span class="insert-text" class:pressable={spec.action} style={textStyle(spec)} aria-label={spec.label} onclick={activate} role="presentation">
		{#if list(spec.runs).length > 0}
			{#each list(spec.runs) as run, index (index)}<span
					style:color={run.color === undefined ? undefined : css(run.color)}
					style:font-weight={run.bold ? "600" : undefined}
					style:font-style={run.italic ? "italic" : undefined}
					style:text-decoration={run.underline ? "underline" : undefined}>{run.text ?? ""}</span
				>{/each}
		{:else}{spec.text ?? ""}{/if}
	</span>
{:else if leaf === "image" && spec.icon && !/^https?:/.test(spec.icon)}
	<Icon name={spec.icon} size={spec.width ?? spec.height ?? 20} color={spec.color} />
{:else if leaf === "image"}
	<img
		class="insert-image"
		class:pressable={spec.action}
		src={spec.uri ?? spec.icon ?? ""}
		alt={spec.label ?? ""}
		style="{viewStyle(spec, true)};object-fit:{spec.cover ? 'cover' : 'contain'}"
		onclick={activate}
		role="presentation"
	/>
{:else if leaf === "slider"}
	<input
		class="insert-slider"
		type="range"
		min="0"
		max={steps}
		value={Math.round((spec.value ?? 0) * steps)}
		style={viewStyle(spec, true)}
		aria-label={spec.label}
		onchange={(event) => press(spec.action ?? "slider", Number(event.currentTarget.value) / steps)}
	/>
{:else if leaf === "placeholder" && spec.type === "lottie" && spec.uri}
	<LottieView src={spec.uri} style="{viewStyle(spec, true)};z-index:auto" />
{:else if leaf === "placeholder" && spec.type === "player" && spec.uri}
	<video class="insert-player" src={spec.uri} style="{viewStyle(spec, true)};object-fit:{spec.cover ? 'cover' : 'contain'}" autoplay loop playsinline muted={spec.muted ?? false}></video>
{:else if leaf === "placeholder" && spec.type === "native" && spec.kind === "rive"}
	<RiveView props={spec.props ?? {}} style={viewStyle(spec, true)} />
{:else if leaf === "placeholder" && spec.type === "native" && spec.kind === "ring"}
	<div class="insert-ring" style={viewStyle(spec, true)} role="progressbar" aria-label={spec.label}></div>
{:else if leaf === "placeholder"}
	<div class="insert-placeholder" style={viewStyle(spec, true)}>{spec.kind ?? spec.type}</div>
{:else}
	<div class="insert-view" class:pressable={spec.action} style={viewStyle(spec, Boolean(spec.row))} aria-label={spec.label} onclick={activate} role="presentation">
		<Inserts specs={spec.children} {press} />
	</div>
{/if}
