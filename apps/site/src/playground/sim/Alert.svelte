<script lang="ts">
	import { list, type AlertEntry } from "./report.ts";

	let { entry, answer }: { entry: AlertEntry; answer: (confirmed: boolean) => void } = $props();

	const buttons = $derived(list(entry.buttons));
</script>

<div class="backdrop center">
	<div class="alert">
		<div class="alert-title">{entry.title ?? ""}</div>
		{#if entry.message}<div class="alert-message">{entry.message}</div>{/if}
		<div class="alert-buttons">
			{#each buttons as label, index (index)}
				{@const confirmed = index === buttons.length - 1 && buttons.length > 1}
				<button class="alert-button" class:danger={confirmed && entry.danger} type="button" onclick={() => answer(confirmed)}>{label}</button>
			{/each}
		</div>
	</div>
</div>
