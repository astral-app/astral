<script lang="ts">
	import Decorated from "./Decorated.svelte";
	import Icon from "./Icon.svelte";
	import InsertArea from "./InsertArea.svelte";
	import { decorations, insertsAt, list, relabel, type Context, type Report, type World } from "./report.ts";

	let { report, world, ctx }: { report: Report; world: World; ctx: Context } = $props();

	const placeholderKey = $derived(`composer.placeholder:${world.channel.id}`);
	const text = $derived(report.composer_text ?? "");
	const dock = $derived(insertsAt(report, "dock"));
	const placeholderDecorations = $derived(decorations(report, placeholderKey));
	const buttons = $derived(list(report.composer_buttons).filter((button) => button.visible !== false));
</script>

<div class="composer-wrap">
	{#if dock.length > 0}<InsertArea entries={dock} {ctx} extra="composer-dock" />{/if}
	<div class="composer">
		<button class="composer-round" type="button">+</button>
		<div class="composer-field">
			<input
				class="composer-input"
				placeholder={relabel(report, placeholderKey, `Message #${world.channel.name}`)}
				value={text}
				onchange={(event) => ctx.push({ kind: "composer_text", text: event.currentTarget.value })}
			/>
			{#if placeholderDecorations.length > 0 && !text}
				<div class="composer-placeholder"><Decorated specs={placeholderDecorations}><span></span></Decorated></div>
			{/if}
			<div class="composer-controls">
				<InsertArea entries={insertsAt(report, "composer")} {ctx} extra="composer-inserts" />
				{#each buttons as button (button.index)}
					<button class="composer-icon plugin" type="button" title={button.label} onclick={() => ctx.push({ kind: "composer_button", index: button.index })}>
						<Icon name={button.icon} size={20} color={button.color ?? "text"} />
					</button>
				{/each}
				<button class="composer-icon" type="button">☺</button>
			</div>
		</div>
		<button class="composer-round {text ? 'send' : 'mic'}" type="button">{text ? "➤" : "🎙"}</button>
	</div>
</div>
