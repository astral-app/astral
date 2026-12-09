<script lang="ts">
	import FieldEditor from "./FieldEditor.svelte";
	import { missingEdit, parentEntry, type Edit, type FieldView, type ScopeValue } from "./engine.ts";

	let { field, values, edit }: { field: FieldView; values: ScopeValue[]; edit: (...edits: Edit[]) => void } = $props();

	let custom = $state(false);

	function insertValue(input: HTMLInputElement | undefined, code: string) {
		if (!input) return;
		const at = input.selectionStart ?? input.value.length;
		const next = `${input.value.slice(0, at)}{${code}}${input.value.slice(at)}`;
		edit({ op: "text", pointer: field.pointer, text: next });
	}

	let textInput = $state<HTMLInputElement>();

	function remove() {
		const unwrap = field.missing.find((item) => item.mode === "unwrap");
		edit(unwrap ? missingEdit(unwrap) : { op: "remove", pointer: parentEntry(field.pointer) });
	}
	const known = $derived(values.some((value) => value.code === field.code));
</script>

<div class="flow-field" class:nested={field.control === "group" || field.control === "builder"}>
	<div class="flow-field-head">
		<span class="flow-field-label" title={field.note}>{field.label}</span>
		{#if field.removable}
			<button class="flow-link" type="button" title="Remove" onclick={remove}>Remove</button>
		{/if}
	</div>
	{#if field.note}<p class="flow-note">{field.note}</p>{/if}
	{#if field.control === "text"}
		<div class="flow-inline">
			<input bind:this={textInput} type="text" value={field.text} onchange={(event) => edit({ op: "text", pointer: field.pointer, text: event.currentTarget.value })} />
			{#if values.length > 0}
				<select class="flow-insert" aria-label="Insert a value" value="" onchange={(event) => { insertValue(textInput, event.currentTarget.value); event.currentTarget.value = ""; }}>
					<option value="" disabled>+ value</option>
					{#each values as value (value.code)}<option value={value.code}>{value.label}</option>{/each}
				</select>
			{/if}
		</div>
	{:else if field.control === "number"}
		<input type="number" value={field.text} onchange={(event) => edit({ op: "set", pointer: field.pointer, lua: event.currentTarget.value || "0" })} />
	{:else if field.control === "toggle"}
		<label class="flow-toggle"><input type="checkbox" checked={field.code === "true"} onchange={(event) => edit({ op: "set", pointer: field.pointer, lua: String(event.currentTarget.checked) })} /> {field.code === "true" ? "Yes" : "No"}</label>
	{:else if field.control === "choice" || field.control === "operator"}
		<select value={field.control === "operator" ? field.code : field.code} onchange={(event) => edit(field.control === "operator" ? { op: "name", pointer: field.pointer, name: event.currentTarget.value } : { op: "set", pointer: field.pointer, lua: event.currentTarget.value })}>
			{#if !field.choices.some((choice) => choice.code === field.code)}<option value={field.code}>{field.text}</option>{/if}
			{#each field.choices as choice (choice.code)}<option value={choice.code}>{choice.label}</option>{/each}
		</select>
	{:else if field.control === "color"}
		<div class="flow-inline">
			<input type="color" value={field.text.slice(0, 7)} onchange={(event) => edit({ op: "text", pointer: field.pointer, text: event.currentTarget.value.toUpperCase() })} />
			<input type="text" value={field.text} onchange={(event) => edit({ op: "text", pointer: field.pointer, text: event.currentTarget.value })} />
		</div>
	{:else if field.control === "name"}
		<input type="text" value={field.text} onchange={(event) => edit({ op: "name", pointer: field.pointer, name: event.currentTarget.value.replace(/[^\w]/g, "_") || "value" })} />
	{:else if field.control === "value"}
		{#if custom}
			<input class="flow-code" type="text" value={field.code} onchange={(event) => edit({ op: "set", pointer: field.pointer, lua: event.currentTarget.value })} />
			<button class="flow-link" type="button" onclick={() => (custom = false)}>Pick a value</button>
		{:else}
			<select value={known ? field.code : "__current"} onchange={(event) => (event.currentTarget.value === "__lua" ? (custom = true) : edit({ op: "set", pointer: field.pointer, lua: event.currentTarget.value }))}>
				{#if !known}<option value="__current">{field.text}</option>{/if}
				{#each values as value (value.code)}<option value={value.code}>{value.label}</option>{/each}
				<option value={'""'}>Some text…</option>
				<option value="__lua">Write it in Lua…</option>
			</select>
		{/if}
	{:else if field.control === "absent"}
		{#each field.missing as item (item.pointer)}<button class="glass-button small" type="button" title={item.note} onclick={() => edit(missingEdit(item))}>Add {item.label.toLowerCase()}</button>{/each}
	{:else if field.control === "flag"}
		<span class="flow-flag">On</span>
	{:else if field.control === "steps"}
		<span class="flow-note">Steps shown in the flow.</span>
	{/if}
	{#if field.fields.length > 0}
		<div class="flow-subfields" class:sentence={field.control === "compare" || field.control === "logic"}>
			{#each field.fields as child (child.pointer)}<FieldEditor field={child} {values} {edit} />{/each}
		</div>
	{/if}
	{#if field.missing.length > 0 && field.control !== "absent"}
		{@const addable = field.missing.filter((item) => item.mode !== "unwrap")}
		{#if addable.length > 0}
			<select class="flow-insert" aria-label="Add an option" value="" onchange={(event) => { const item = addable[Number(event.currentTarget.value)]; if (item) edit(missingEdit(item)); event.currentTarget.value = ""; }}>
				<option value="" disabled>+ add {field.control === "builder" ? "a style" : "an option"}</option>
				{#each addable as item, index (item.label + index)}<option value={String(index)} title={item.note}>{item.label}</option>{/each}
			</select>
		{/if}
	{/if}
</div>
