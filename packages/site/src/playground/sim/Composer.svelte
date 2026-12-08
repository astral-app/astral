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
	const commands = $derived(list(report.commands));

	let draft = $state("");
	const typed = $derived(draft || text);
	const suggestions = $derived(typed.startsWith("/") && !typed.includes(" ") ? commands.filter((command) => command.name.startsWith(typed.slice(1))) : []);

	function send() {
		const value = typed;
		draft = "";
		if (value.trim()) ctx.push({ kind: "send", text: value });
	}
</script>

<div class="composer-wrap">
	{#if suggestions.length > 0}
		<div class="command-picker">
			{#each suggestions as command (command.name)}
				<button type="button" class="command-row" onclick={() => (draft = `/${command.name} `)}>
					<span class="command-name">/{command.name}</span><span class="command-description">{command.description}</span>
				</button>
			{/each}
		</div>
	{/if}
	{#if dock.length > 0}<InsertArea entries={dock} {ctx} extra="composer-dock" />{/if}
	<div class="composer">
		<button class="composer-round" type="button">+</button>
		<div class="composer-field">
			<input
				class="composer-input"
				placeholder={relabel(report, placeholderKey, `Message #${world.channel.name}`)}
				value={typed}
				oninput={(event) => (draft = event.currentTarget.value)}
				onkeydown={(event) => {
					if (event.key !== "Enter" || event.isComposing) return;
					event.preventDefault();
					send();
				}}
			/>
			{#if placeholderDecorations.length > 0 && !typed}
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
		<button class="composer-round {typed ? 'send' : 'mic'}" type="button" aria-label={typed ? "Send" : "Voice message"} onclick={send}>{typed ? "➤" : "🎙"}</button>
	</div>
</div>
