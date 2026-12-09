<script lang="ts">
	import type { SheetButton } from "./report.ts";

	let { button, act }: { button: SheetButton; act: (action: string, value?: unknown) => void } = $props();
</script>

<button class="sheet-button {button.style ?? 'secondary'}" type="button" onclick={() => act(button.action ?? button.label ?? "", button.value)}>
	{button.label ?? button.title ?? button.content ?? ""}
</button>
