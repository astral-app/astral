<script lang="ts">
	import FieldEditor from "./FieldEditor.svelte";
	import { categoryColor, type Edit, type Lane, type Step } from "./engine.ts";

	let { step, lane, edit, close }: { step: Step | null; lane: Lane | null; edit: (...edits: Edit[]) => void; close: () => void } = $props();

	let lua = $state<string | null>(null);

	const pointer = $derived(step?.pointer ?? lane?.pointer ?? "");
	const block = $derived(pointer.replace(/\/statements\/\d+$/, ""));
	const index = $derived(Number(pointer.match(/(\d+)$/)?.[1] ?? 0));
	const code = $derived(step?.code ?? lane?.code ?? "");
	const values = $derived(step?.values ?? []);

	$effect(() => {
		void pointer;
		lua = null;
	});

	function remove() {
		edit({ op: "remove", pointer });
		close();
	}
</script>

<div class="flow-inspector-body">
	{#if step}
		<span class="flow-inspector-category" style:color={categoryColor(step.category)}>{step.category}</span>
		<h3>{step.title}</h3>
		{#each step.fields as field (field.pointer)}<FieldEditor {field} {values} {edit} />{/each}
		{#each step.branches.filter((branch) => branch.condition) as branch (branch.block)}
			{#if branch.condition}
				<div class="flow-condition-editor">
					<span class="flow-field-label">{branch.label}</span>
					<FieldEditor field={branch.condition} {values} {edit} />
				</div>
			{/if}
		{/each}
		{#if step.kind === "router"}
			<div class="flow-actions">
				<button class="glass-button small" type="button" onclick={() => edit({ op: "or_if", pointer: step.pointer })}>Add “or if”</button>
				{#if !step.branches.some((branch) => branch.label === "Otherwise")}
					<button class="glass-button small" type="button" onclick={() => edit({ op: "otherwise", pointer: step.pointer })}>Add “otherwise”</button>
				{/if}
			</div>
		{/if}
	{:else if lane}
		<span class="flow-inspector-category" style:color={categoryColor(lane.category)}>{lane.kind === "setup" ? "Start" : lane.kind === "reusable" ? "Reusable steps" : "Trigger"}</span>
		<h3>{lane.title}</h3>
		{#each lane.fields as field (field.pointer)}<FieldEditor {field} values={[]} {edit} />{/each}
		{#if lane.kind === "setup"}<p class="flow-note">Steps here run once, when the plugin starts. Add triggers below to react to Discord.</p>{/if}
	{/if}
	{#if pointer}
		<div class="flow-actions">
			<button class="glass-button small" type="button" disabled={index === 0} onclick={() => edit({ op: "move", pointer, block, index: index - 1 })}>Move earlier</button>
			<button class="glass-button small" type="button" onclick={() => edit({ op: "move", pointer, block, index: index + 2 })}>Move later</button>
			<button class="glass-button small danger" type="button" onclick={remove}>Delete</button>
		</div>
		<details class="flow-lua" bind:open={() => lua !== null, (open) => (lua = open ? code : null)}>
			<summary>Lua for this {step ? "step" : "trigger"}</summary>
			{#if lua !== null}
				<textarea class="flow-code-area" bind:value={lua}></textarea>
				<button class="glass-button small" type="button" disabled={lua === code} onclick={() => lua !== null && edit({ op: "replace", pointer, lua })}>Apply</button>
			{/if}
		</details>
	{/if}
</div>
