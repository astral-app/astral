<script lang="ts">
	import Icon from "../sim/Icon.svelte";
	import { PREVIEW_ROWS, type IconPack } from "./icon-pack.ts";

	let { pack }: { pack: IconPack } = $props();

	const replaced = $derived(Object.keys(pack.icons));
</script>

<div class="screen icon-preview">
	<div class="screen-header"><span class="screen-title">{pack.name || "Icons"}</span></div>
	<div class="settings-group">
		{#each PREVIEW_ROWS as name (name)}
			<div class="settings-row">
				<Icon {name} size={22} />
				<span class="settings-row-title">{name.replace(/^ic_mana_/, "").replace(/_/g, " ")}</span>
			</div>
		{/each}
	</div>
	<div class="icon-preview-caption">{replaced.length > 0 ? "Your icons" : "Add PNGs on the left to see them here and across the screens."}</div>
	<div class="icon-preview-grid">
		{#each replaced as name (name)}<Icon {name} size={30} />{/each}
	</div>
</div>
