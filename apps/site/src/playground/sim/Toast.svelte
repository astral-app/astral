<script lang="ts">
	import { fly } from "svelte/transition";
	import { list, type ToastEntry } from "./report.ts";

	let { entry, press, close }: { entry: ToastEntry; press: (button: number) => void; close: () => void } = $props();

	const MARKS: Record<string, string> = { success: "✓", info: "i", warning: "!", error: "×" };
</script>

<div
	class="toast tone-{entry.tone ?? 'plain'}"
	transition:fly={{ y: -12, duration: 220 }}
	onclick={(event) => !(event.target as HTMLElement).closest("button") && close()}
	role="presentation"
>
	<div class="toast-icon">{MARKS[entry.tone ?? ""] ?? "★"}</div>
	<div class="toast-text">
		<div class="toast-title">{entry.title ?? ""}</div>
		{#if entry.content}<div class="toast-content">{entry.content}</div>{/if}
	</div>
	{#if list(entry.buttons).length > 0}
		<div class="toast-buttons">
			{#each list(entry.buttons) as button, index (index)}
				<button class="toast-button {button.variant ?? 'secondary'}" type="button" onclick={() => press(index + 1)}>{button.content ?? ""}</button>
			{/each}
		</div>
	{/if}
	{#if typeof entry.progress === "number"}
		<div class="toast-progress" style:--progress={String(Math.max(0, Math.min(1, entry.progress)))}></div>
	{/if}
</div>
