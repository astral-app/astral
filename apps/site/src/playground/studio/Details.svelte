<script lang="ts">
	import Field from "./Field.svelte";
	import Section from "./Section.svelte";

	let { addon }: { addon: { name: string; version: string; description: string } } = $props();
</script>

<Section title="Details">
	<Field label="Name"><input class="builder-input" bind:value={addon.name} /></Field>
	<Field label="Version"><input class="builder-input" bind:value={addon.version} /></Field>
	<Field label="Description"><input class="builder-input" bind:value={addon.description} /></Field>
</Section>
