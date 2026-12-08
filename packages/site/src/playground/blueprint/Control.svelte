<script lang="ts">
	import type { Control } from "./engine.ts";

	let { control, value, change, label }: { control: Control; value: unknown; change: (value: unknown) => void; label: string } = $props();

	const shown = $derived(value ?? control.default);
</script>

{#if control.type === "boolean"}
	<input class="graph-control" type="checkbox" aria-label={label} checked={Boolean(shown)} onchange={(event) => change(event.currentTarget.checked)} />
{:else if control.type === "select"}
	<select class="graph-control" aria-label={label} value={String(shown)} onchange={(event) => change(event.currentTarget.value)}>
		{#each control.options ?? [] as option (option)}<option value={option}>{option}</option>{/each}
	</select>
{:else if control.type === "number"}
	<input class="graph-control" type="number" aria-label={label} value={Number(shown)} oninput={(event) => change(Number(event.currentTarget.value))} />
{:else}
	<input
		class="graph-control"
		class:code={control.type === "code"}
		type="text"
		spellcheck="false"
		aria-label={label}
		placeholder={control.type === "code" ? "nil" : ""}
		value={String(shown ?? "")}
		oninput={(event) => change(event.currentTarget.value)}
	/>
{/if}
