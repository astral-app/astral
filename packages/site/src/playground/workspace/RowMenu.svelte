<script lang="ts" module>
	export type RowAction = { label: string; run: () => void; danger?: boolean };
</script>

<script lang="ts">
	import { DropdownMenu } from "bits-ui";

	let { label, actions }: { label: string; actions: RowAction[] } = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<button {...props} class="row-menu-trigger" aria-label={label} title={label} onclick={(event) => event.stopPropagation()}>⋯</button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Portal>
		<DropdownMenu.Content class="glass-menu compact" sideOffset={4} align="end">
			{#each actions as action (action.label)}
				<DropdownMenu.Item class="glass-menu-item {action.danger ? 'danger' : ''}" onSelect={action.run}>{action.label}</DropdownMenu.Item>
			{/each}
		</DropdownMenu.Content>
	</DropdownMenu.Portal>
</DropdownMenu.Root>
