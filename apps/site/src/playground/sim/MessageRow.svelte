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

	const HOLD_MS = 450;
	const HOLD_SLOP = 8;
	let hold: ReturnType<typeof setTimeout> | undefined;
	let origin = { x: 0, y: 0 };

	function open(event: MouseEvent) {
		event.preventDefault();
		ctx.openMenu(message.id);
	}

	function press(event: PointerEvent) {
		if (event.button !== 0 || (event.target as Element).closest("a, button, input")) return;
		origin = { x: event.clientX, y: event.clientY };
		clearTimeout(hold);
		hold = setTimeout(() => ctx.openMenu(message.id), HOLD_MS);
	}

	function drift(event: PointerEvent) {
		if (Math.hypot(event.clientX - origin.x, event.clientY - origin.y) > HOLD_SLOP) clearTimeout(hold);
	}

	function release() {
		clearTimeout(hold);
	}

	function openProfile(event: MouseEvent) {
		event.stopPropagation();
		ctx.navigate("profile");
	}
</script>

<div
	class="message"
	class:grouped
	class:bubble={style?.bubble}
	class:mentioned
	style:background={style ? css(style.color) : undefined}
	style:border-radius={style?.radius === undefined ? undefined : `${style.radius}px`}
	onpointerdown={press}
	onpointermove={drift}
	onpointerup={release}
	onpointerleave={release}
	onpointercancel={release}
	oncontextmenu={open}
	role="presentation"
>
	<div class="gutter">
		{#if !grouped}<button class="avatar-button" type="button" aria-label="Open profile" onclick={openProfile}><Avatar user={message.author} size={40} /></button>{/if}
	</div>
	<div class="message-body">
		{#if !grouped}
			<div class="author-line">
				<Decorated specs={decorations(report, authorKey)}>
					<button class="author" type="button" onclick={openProfile} style:color={message.author.id === world.me ? "#c9cdfb" : undefined}>{relabel(report, authorKey, nameOf(message.author))}</button>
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
