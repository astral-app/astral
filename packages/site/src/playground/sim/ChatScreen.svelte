<script lang="ts">
	import Composer from "./Composer.svelte";
	import Decorated from "./Decorated.svelte";
	import InsertArea from "./InsertArea.svelte";
	import MessageRow from "./MessageRow.svelte";
	import NavBar from "./NavBar.svelte";
	import { decorations, insertsAt, list, relabel, type Context, type Report, type World } from "./report.ts";

	let { report, world, ctx }: { report: Report; world: World; ctx: Context } = $props();

	const channel = $derived(world.channel);
	const messages = $derived(list(world.messages));
	const top = $derived(insertsAt(report, "header"));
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

{#snippet members()}
	<button class="nav-action" type="button" onclick={() => ctx.navigate("members")}>👥</button>
{/snippet}

<div class="screen chat">
	<NavBar back={() => ctx.navigate("profile")} trailing={members}>
		<span class="channel-title">
			<span class="hash">#</span>
			<Decorated specs={decorations(report, `channel.name:${channel.id}`)}><span>{relabel(report, `channel.name:${channel.id}`, channel.name)}</span></Decorated>
		</span>
	</NavBar>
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
