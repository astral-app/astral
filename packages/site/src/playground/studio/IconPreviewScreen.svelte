<script lang="ts">
	import { ICON_NAMES } from "../icon-names.ts";
	import Icon from "../sim/Icon.svelte";
	import type { IconPack } from "./icon-pack.ts";

	let { pack }: { pack: IconPack } = $props();

	let query = $state("");

	const replaced = $derived(new Set(Object.keys(pack.icons)));
	const label = (name: string) => name.replace(/^ic_mana_/, "").replace(/^ic_/, "").replace(/_/g, " ");
	const shown = $derived(
		[...new Set([...replaced, ...ICON_NAMES])]
			.filter((name) => label(name).includes(query.trim().toLowerCase()))
			.sort((left, right) => Number(replaced.has(right)) - Number(replaced.has(left)) || left.localeCompare(right)),
	);
</script>

<div class="screen icon-preview">
	<div class="screen-header"><span class="screen-title">{pack.name || "Icons"}</span></div>
	<input class="icon-preview-search" type="search" placeholder="Search {ICON_NAMES.length} icons" bind:value={query} aria-label="Search icons" />
	<div class="icon-preview-caption">{replaced.size > 0 ? `${replaced.size} replaced, shown first` : "Add PNGs on the left to replace any of these."}</div>
	<div class="icon-preview-all">
		{#each shown as name (name)}
			<div class="icon-preview-cell" class:replaced={replaced.has(name)} title={name}>
				<Icon {name} size={26} />
				<span>{label(name)}</span>
			</div>
		{/each}
	</div>
</div>
