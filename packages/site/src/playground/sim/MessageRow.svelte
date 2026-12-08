<script lang="ts">
	import Avatar from "./Avatar.svelte";
	import Decorated from "./Decorated.svelte";
	import InsertArea from "./InsertArea.svelte";
	import Markdown from "./Markdown.svelte";
	import { css, decorations, insertsAt, list, nameOf, relabel, type Context, type Message, type Report, type World } from "./report.ts";

	let { message, report, world, ctx, grouped }: { message: Message; report: Report; world: World; ctx: Context; grouped: boolean } = $props();

	const style = $derived(report.backgrounds?.[message.id]);
	const mentioned = $derived(list(message.mentions).some((user) => user.id === world.me));
	const extra = $derived(insertsAt(report, "message", message.id));
	const authorKey = $derived(`message.author:${message.id}`);

	function open(event: MouseEvent) {
		event.preventDefault();
		ctx.openMenu(message.id);
	}
</script>

<div
	class="message"
	class:grouped
	class:bubble={style?.bubble}
	class:mentioned
	style:background={style ? css(style.color) : undefined}
	style:border-radius={style?.radius === undefined ? undefined : `${style.radius}px`}
	onclick={open}
	oncontextmenu={open}
	role="presentation"
>
	<div class="gutter">
		{#if !grouped}<Avatar user={message.author} size={40} />{/if}
	</div>
	<div class="message-body">
		{#if !grouped}
			<div class="author-line">
				<Decorated specs={decorations(report, authorKey)}>
					<span class="author" style:color={message.author.id === world.me ? "#c9cdfb" : undefined}>{relabel(report, authorKey, nameOf(message.author))}</span>
				</Decorated>
				{#if message.author.bot}<span class="app-tag">APP</span>{/if}
				<span class="timestamp">Today at 12:{message.timestamp?.slice(14, 16) ?? "00"} PM</span>
			</div>
		{/if}
		<Markdown text={message.content} {world} />
		{#if message.ephemeral}<div class="ephemeral-note">Only you can see this message</div>{/if}
		{#if extra.length > 0}<InsertArea entries={extra} {ctx} extra="message-inserts" message={message.id} />{/if}
	</div>
</div>
