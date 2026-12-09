<script lang="ts">
	import Composer from "./Composer.svelte";
	import Decorated from "./Decorated.svelte";
	import Glyph from "./Glyph.svelte";
	import InsertArea from "./InsertArea.svelte";
	import MessageRow from "./MessageRow.svelte";
	import { decorations, insertsAt, list, relabel, type Context, type Report, type World } from "./report.ts";

	let { report, world, ctx }: { report: Report; world: World; ctx: Context } = $props();

	const channel = $derived(world.channel);
	const messages = $derived(list(world.messages));
	const top = $derived(insertsAt(report, "header"));
	const online = $derived(Object.keys(world.users ?? {}).length);
	let scroller = $state<HTMLDivElement>();
	let pinned = true;

	$effect.pre(() => {
		void messages.length;
		if (scroller) pinned = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 24;
	});

	$effect(() => {
		void messages.length;
		if (scroller && pinned) scroller.scrollTop = scroller.scrollHeight;
	});
</script>

<div class="screen chat">
	<header class="chat-header">
		<button class="chat-header-icon" type="button" aria-label="Back"><Glyph name="back" /></button>
		<button class="chat-header-title" type="button" onclick={() => ctx.navigate("members")}>
			<span class="chat-header-name">
				<span class="chat-header-hash"><Glyph name="hash" size={18} /></span>
				<Decorated specs={decorations(report, `channel.name:${channel.id}`)}><span>{relabel(report, `channel.name:${channel.id}`, channel.name)}</span></Decorated>
				<span class="chat-header-chevron"><Glyph name="chevron" size={16} stroke={2.5} /></span>
			</span>
			<span class="chat-header-status"><span class="online-dot"></span>{online} Online</span>
		</button>
		<button class="chat-header-icon muted" type="button" aria-label="Search"><Glyph name="search" /></button>
	</header>
	{#if top.length > 0}<InsertArea entries={top} {ctx} extra="header-inserts" />{/if}
	<div class="messages" bind:this={scroller}>
		<div class="channel-welcome">
			<div class="welcome-hash">#</div>
			<div class="welcome-title">Welcome to #{channel.name}!</div>
			<div class="welcome-text">This is the start of the #{channel.name} channel.</div>
		</div>
		{#each messages as message, index (message.id)}
			<MessageRow {message} {report} {world} {ctx} grouped={messages[index - 1]?.author?.id === message.author.id} />
		{/each}
	</div>
	<Composer {report} {world} {ctx} />
</div>
