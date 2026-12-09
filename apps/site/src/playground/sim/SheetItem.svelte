<script lang="ts">
	import Avatar from "./Avatar.svelte";
	import Icon from "./Icon.svelte";
	import Markdown from "./Markdown.svelte";
	import Self from "./SheetItem.svelte";
	import SheetButton from "./SheetButton.svelte";
	import { css, list, nameOf, type SheetItem, type World } from "./report.ts";

	let { item, act, world }: { item: SheetItem | string | null; act: (action: string, value?: unknown) => void; world?: World } = $props();

	const NAMED_COLORS = ["primary", "muted", "link", "positive", "danger"];
	const spec = $derived(item && typeof item === "object" ? item : null);
	const customColor = $derived(spec?.color && !NAMED_COLORS.includes(spec.color) ? css(spec.color) : undefined);
	const author = $derived(spec?.message?.author ?? spec?.author ?? (world ? world.users?.[world.me] : undefined));

	function submit(event: KeyboardEvent & { currentTarget: HTMLInputElement | HTMLTextAreaElement }) {
		if (event.key !== "Enter" || event.shiftKey || !spec) return;
		event.preventDefault();
		act(spec.action ?? "input", event.currentTarget.value);
	}
</script>

{#if !spec}
	<div class="sheet-text">{String(item ?? "")}</div>
{:else if spec.type === "heading"}
	<div class="sheet-heading" data-color={spec.color} style:color={customColor} style:text-align={spec.align}>{spec.text ?? ""}</div>
{:else if spec.type === "text"}
	<Markdown text={spec.text ?? ""} {world} extra="sheet-text" color={spec.color} align={spec.align} />
{:else if spec.type === "code"}
	<pre class="sheet-code">{spec.text ?? ""}</pre>
{:else if spec.type === "message"}
	<div class="sheet-message">
		<Avatar user={author} size={32} />
		<div>
			<div class="author">{nameOf(author)}</div>
			<Markdown text={spec.message?.content ?? spec.content ?? spec.text ?? ""} {world} />
		</div>
	</div>
{:else if spec.type === "divider"}
	<hr class="sheet-divider" />
{:else if spec.type === "spacer"}
	<div style:height="{spec.size ?? 8}px"></div>
{:else if spec.type === "image" || spec.type === "video"}
	<img class="sheet-image" src={spec.url ?? spec.uri ?? ""} alt={spec.label ?? ""} style:height={spec.height ? `${spec.height}px` : undefined} />
{:else if spec.type === "icon"}
	<Icon name={spec.icon ?? spec.name} size={spec.size ?? 24} color={spec.color} />
{:else if spec.type === "attachment"}
	<div class="sheet-attachment">{spec.name ?? spec.filename ?? "attachment"}</div>
{:else if spec.type === "web"}
	<div class="sheet-web">Web view: {spec.source ?? spec.url ?? ""}</div>
{:else if spec.type === "input"}
	<label class="sheet-input">
		{#if spec.label}<span class="sheet-input-label">{spec.label}</span>{/if}
		{#if spec.multiline}
			<textarea placeholder={spec.placeholder ?? ""} value={spec.value ?? ""} onkeydown={submit} onchange={(event) => act(spec.action ?? "input", event.currentTarget.value)}></textarea>
		{:else}
			<input placeholder={spec.placeholder ?? ""} value={spec.value ?? ""} onkeydown={submit} onchange={(event) => act(spec.action ?? "input", event.currentTarget.value)} />
		{/if}
	</label>
{:else if spec.type === "button"}
	<SheetButton button={spec} {act} />
{:else if spec.type === "buttons"}
	<div class={spec.direction === "row" ? "sheet-row" : "sheet-buttons"}>
		{#each list(spec.buttons) as button, index (index)}<SheetButton {button} {act} />{/each}
	</div>
{:else if spec.type === "row" || spec.type === "column"}
	<div class={spec.type === "row" ? "sheet-row" : "sheet-column"}>
		{#each list(spec.items ?? spec.children) as child, index (index)}<Self item={child} {act} {world} />{/each}
	</div>
{:else}
	<div class="sheet-unknown">{spec.type ?? "item"}</div>
{/if}
