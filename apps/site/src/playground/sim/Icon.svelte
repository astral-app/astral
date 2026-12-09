<script lang="ts">
	import Glyph, { type GlyphName } from "./Glyph.svelte";
	import { iconSource } from "./icons.svelte.ts";
	import { css, type Color } from "./report.ts";

	let { name, size = 18, color }: { name?: string; size?: number; color?: Color } = $props();

	const value = $derived(String(name ?? ""));
	const source = $derived(iconSource(value));
	const glyph = $derived(glyphFor(value));

	const GLYPHS: [RegExp, GlyphName][] = [
		[/reply|arrow_angle_left/, "reply"],
		[/arrow_right|forward|share/, "forward"],
		[/thread/, "thread"],
		[/copy|clipboard/, "copy"],
		[/unread/, "unread"],
		[/pin/, "pin"],
		[/apps|grid/, "apps"],
		[/trash|delete/, "trash"],
		[/settings|gear|cog/, "settings"],
		[/bell|notification/, "bell"],
		[/star|favorite/, "star"],
		[/link/, "link"],
		[/edit|pencil/, "edit"],
		[/eye|visib/, "eye"],
		[/info|help|question/, "info"],
		[/search|magnifying/, "search"],
		[/members|people|friends|group/, "members"],
		[/emoji|smile|reaction/, "emoji"],
		[/mic|voice/, "mic"],
		[/send/, "send"],
		[/plus|add/, "plus"],
		[/chat|message/, "chat"],
	];

	function glyphFor(name: string): GlyphName | undefined {
		const key = name.replace(/^res:\/\//, "").toLowerCase();
		return GLYPHS.find(([pattern]) => pattern.test(key))?.[1];
	}
</script>

{#if source}
	<img class="icon-image" src={source} alt="" style:width="{size}px" style:height="{size}px" />
{:else if glyph}
	<span class="icon-line" style:color={css(color, "currentColor")}><Glyph name={glyph} {size} /></span>
{:else}
	<span class="icon-glyph" title={value.replace(/^res:\/\//, "")} style:width="{size}px" style:height="{size}px" style:color={css(color, "currentColor")}></span>
{/if}
