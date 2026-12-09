<script lang="ts">
	import BranchRow from "./BranchRow.svelte";
	import { categoryColor, type Branch } from "./engine.ts";
	import { canLand, type Wiring } from "./wiring.ts";

	let { branch, selected, select, wiring }: { branch: Branch; selected: string | null; select: (pointer: string) => void; wiring: Wiring } = $props();

	let hovered = $state<number | null>(null);
	const landing = $derived(canLand(wiring.carried, branch.block));
</script>

{#snippet arrow(index: number)}
	<button
		class="flow-arrow"
		class:landing={landing && hovered === index}
		class:open={landing}
		type="button"
		title="Add a step here"
		onclick={() => wiring.add(branch.block, index)}
		ondragover={(event) => {
			if (!landing) return;
			event.preventDefault();
			hovered = index;
		}}
		ondragleave={() => (hovered = null)}
		ondrop={(event) => {
			event.preventDefault();
			hovered = null;
			wiring.land(branch.block, index);
		}}
	>
		<span class="flow-arrow-plus">+</span>
	</button>
{/snippet}

<div class="flow-branch">
	{#if branch.label || branch.condition || branch.inputs.length > 0}
		<div class="flow-branch-label">
			{#if branch.label}<span class="flow-branch-name">{branch.label}</span>{/if}
			{#if branch.condition}<span class="flow-condition">{branch.condition.text}</span>{/if}
			{#if branch.inputs.length > 0}<span class="flow-inputs">gets {branch.inputs.map((input) => input.label).join(", ")}</span>{/if}
		</div>
	{/if}
	<div class="flow-row" data-block={branch.block}>
		<span class="flow-event start" title="Start"></span>
		{#each branch.steps as step (step.pointer)}
			{@render arrow(step.index)}
			<div class="flow-step-wrap">
				<div class="flow-node" class:carried={wiring.carried === step.pointer}>
					<button
						class="flow-step"
						class:selected={selected === step.pointer}
						class:router={step.kind === "router"}
						type="button"
						draggable="true"
						data-step={step.pointer}
						style:--category={categoryColor(step.category)}
						onclick={() => select(step.pointer)}
						ondragstart={(event) => {
							event.dataTransfer?.setData("text/plain", step.pointer);
							wiring.carry(step.pointer);
						}}
						ondragend={() => wiring.carry("")}
					>
						<span class="flow-step-category">{step.category}</span>
						<span class="flow-step-title">{step.title}</span>
						{#if step.summary}<span class="flow-step-summary">{step.summary}</span>{/if}
					</button>
					<span class="flow-handle" role="presentation" title="Drag to connect the next step" onpointerdown={(event) => wiring.connect(step, branch.block, event)}></span>
				</div>
				{#if step.branches.length > 0}
					<div class="flow-nested">
						{#each step.branches as inner (inner.block)}<BranchRow branch={inner} {selected} {select} {wiring} />{/each}
					</div>
				{/if}
			</div>
		{/each}
		{@render arrow(branch.end)}
		<span class="flow-event end" title="End"></span>
	</div>
</div>
