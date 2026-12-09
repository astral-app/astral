<script lang="ts">
	import Icon from "./Icon.svelte";
	import { list, type Action, type Context, type Report, type World } from "./report.ts";

	let { report, world, messageId, ctx }: { report: Report; world: World; messageId: string; ctx: Context } = $props();

	const NATIVE: [string, string][] = [
		["Reply", "ic_mana_chat"],
		["Forward", "ic_mana_chat_arrow_right"],
		["Create Thread", "ic_mana_thread"],
		["Copy Text", "ic_mana_copy"],
		["Mark Unread", "ic_mana_chat_mark_unread"],
		["Pin Message", "ic_mana_pin"],
		["Apps", "ic_mana_apps"],
	];
	const message = $derived(list(world.messages).find((candidate) => candidate.id === messageId));
	const actions = $derived(list(report.actions));
	const visible = (entries: Action[]) => entries.filter((entry) => message && !entry.hidden?.[message.id]);
	const top = $derived(visible(actions.filter((entry) => entry.place === "top")));
	const beforeDelete = $derived(visible(actions.filter((entry) => entry.place === "before_delete")));
	const rest = $derived(visible(actions.filter((entry) => entry.place !== "top" && entry.place !== "before_delete")));
	const menu = $derived(visible(list(report.menu_actions)));
	const own = $derived(message?.author.id === world.me);

	function choose(kind: string, entry: Action) {
		if (!message) return;
		ctx.closeMenu();
		ctx.push({ kind, index: entry.index, message: message.id });
	}
</script>

{#snippet rows(entries: Action[], kind: string)}
	{#each entries as entry (entry.index)}
		<div class="menu-row" class:danger={entry.danger} onclick={() => choose(kind, entry)} role="presentation">
			<Icon name={entry.icon} size={18} /><span>{(message && entry.labels?.[message.id]) ?? entry.label}</span>
		</div>
	{/each}
{/snippet}

{#if message}
	<div class="backdrop" onclick={(event) => event.target === event.currentTarget && ctx.closeMenu()} role="presentation">
		<div class="sheet menu">
			<div class="grabber"></div>
			<div class="menu-reactions">
				{#each ["👍", "❤️", "😂", "🎉", "👀", "+"] as emoji (emoji)}<span class="menu-reaction">{emoji}</span>{/each}
			</div>
			{#if top.length > 0}<div class="menu-card">{@render rows(top, "action")}</div>{/if}
			<div class="menu-card">
				{#each NATIVE as [title, name] (title)}<div class="menu-row native"><Icon {name} size={18} /><span>{title}</span></div>{/each}
			</div>
			{#if rest.length + menu.length > 0}<div class="menu-card">{@render rows(rest, "action")}{@render rows(menu, "menu")}</div>{/if}
			{#if beforeDelete.length > 0 || own}
				<div class="menu-card">
					{@render rows(beforeDelete, "action")}
					{#if own}<div class="menu-row danger native"><Icon name="ic_mana_trash" size={18} /><span>Delete Message</span></div>{/if}
				</div>
			{/if}
		</div>
	</div>
{/if}
