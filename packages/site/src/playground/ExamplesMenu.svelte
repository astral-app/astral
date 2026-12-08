<script lang="ts" module>
	export type ExampleEntry = { name: string; description?: string; kinds?: string[] };
</script>

<script lang="ts">
	import { glass } from "@surdeddd/liquidglass/svelte";
	import { DropdownMenu } from "bits-ui";
	import { CONTROL } from "../ui/glass.ts";

	let { title, heading, entries, pick }: { title: string; heading: string; entries: ExampleEntry[]; pick: (entry: ExampleEntry) => void } = $props();
</script>

{#if entries.length > 0}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<button {...props} class="glass-button" {@attach glass(CONTROL)}>{title}<span class="glass-chevron">▼</span></button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Portal>
			<DropdownMenu.Content class="glass-menu" sideOffset={8} align="start">
				{#if heading}<div class="glass-menu-heading">{heading}</div>{/if}
				{#each entries as entry (entry.name)}
					<DropdownMenu.Item class="glass-menu-item" onSelect={() => pick(entry)}>
						<span class="glass-menu-item-head">
							{entry.name}
							{#each entry.kinds ?? [] as kind (kind)}<span class="glass-menu-kind">{kind}</span>{/each}
						</span>
						{#if entry.description}<span class="glass-menu-description">{entry.description}</span>{/if}
					</DropdownMenu.Item>
				{/each}
			</DropdownMenu.Content>
		</DropdownMenu.Portal>
	</DropdownMenu.Root>
{/if}
