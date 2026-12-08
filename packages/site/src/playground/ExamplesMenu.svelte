<script lang="ts" module>
	export type ExampleEntry = { name: string; description?: string; kinds?: string[] };
</script>

<script lang="ts">
	import { DropdownMenu } from "bits-ui";

	let { title, heading, entries, pick }: { title: string; heading: string; entries: ExampleEntry[]; pick: (entry: ExampleEntry) => void } = $props();
</script>

{#if entries.length > 0}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger class="examples-button">
			<span class="examples-label">{title}</span><span class="examples-chevron">▾</span>
		</DropdownMenu.Trigger>
		<DropdownMenu.Portal>
			<DropdownMenu.Content class="examples-list" sideOffset={6} align="start">
				{#if heading}<div class="examples-heading">{heading}</div>{/if}
				{#each entries as entry (entry.name)}
					<DropdownMenu.Item class="examples-item" onSelect={() => pick(entry)}>
						<span class="examples-item-head">
							<span class="examples-item-name">{entry.name}</span>
							{#each entry.kinds ?? [] as kind (kind)}<span class="examples-kind">{kind}</span>{/each}
						</span>
						{#if entry.description}<span class="examples-item-description">{entry.description}</span>{/if}
					</DropdownMenu.Item>
				{/each}
			</DropdownMenu.Content>
		</DropdownMenu.Portal>
	</DropdownMenu.Root>
{/if}
