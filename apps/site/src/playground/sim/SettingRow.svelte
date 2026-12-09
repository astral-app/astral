<script lang="ts">
	import Switch from "./Switch.svelte";
	import { list, type Context, type SettingRow } from "./report.ts";

	let { row, ctx }: { row: SettingRow; ctx: Context } = $props();

	let shown = $state(0);
	const set = (value: unknown) => ctx.push({ kind: "setting", key: row.key, value });
	const text = $derived(typeof row.value === "string" ? row.value : "");
	const number = $derived(typeof row.value === "number" ? row.value : 0);
	const optionTitle = $derived(list(row.options).find((option) => option.value === row.value)?.title ?? String(row.value ?? ""));

	$effect.pre(() => {
		shown = number;
	});
</script>

<div
	class="settings-row kind-{row.kind}"
	title={row.kind === "choice" ? optionTitle : undefined}
	onclick={() => row.kind === "button" && ctx.push({ kind: "setting_button", key: row.key })}
	role="presentation"
>
	{#if row.kind === "notice"}<span class="notice-mark">ⓘ</span>{/if}
	<div class="settings-row-text">
		<div class="settings-row-title">{row.title ?? row.key}</div>
		{#if row.subtitle}<div class="settings-row-subtitle">{row.subtitle}</div>{/if}
	</div>
	{#if row.kind === "switch"}
		<Switch on={row.value === true} change={set} label={row.title} />
	{:else if row.kind === "choice"}
		<select class="row-select" value={text} onchange={(event) => set(event.currentTarget.value)}>
			{#each list(row.options) as option (option.value)}<option value={option.value}>{option.title ?? option.value}</option>{/each}
		</select>
	{:else if row.kind === "number"}
		<div class="row-number">
			<input
				type="range"
				min={row.min ?? 0}
				max={row.max ?? 100}
				step={row.step ?? 1}
				value={number}
				oninput={(event) => (shown = Number(event.currentTarget.value))}
				onchange={(event) => set(Number(event.currentTarget.value))}
			/>
			<span class="row-number-value">{shown}</span>
		</div>
	{:else if row.kind === "text"}
		<input class="row-text" value={text} onchange={(event) => set(event.currentTarget.value)} />
	{:else if row.kind === "color"}
		<input class="row-color" type="color" value={/^#[0-9a-f]{6}$/i.test(text) ? text : "#5865f2"} onchange={(event) => set(event.currentTarget.value)} />
	{:else if row.kind === "button"}
		<span class="row-chevron">{row.detail ? `${row.detail} ›` : "›"}</span>
	{/if}
</div>
