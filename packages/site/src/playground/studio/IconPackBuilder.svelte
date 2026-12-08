<script lang="ts">
	import { ICON_NAMES } from "../icon-names.ts";
	import Icon from "../sim/Icon.svelte";
	import Details from "./Details.svelte";
	import Field from "./Field.svelte";
	import Section from "./Section.svelte";
	import { iconName, pickFiles, readFile, type IconPack } from "./icon-pack.ts";

	let { pack }: { pack: IconPack } = $props();

	const SHOWN_ICONS = 120;
	const PNG = /\.png$/i;

	let query = $state("");
	let replacedOnly = $state(false);
	let over = $state(false);

	const names = $derived(
		[...new Set([...ICON_NAMES, ...Object.keys(pack.icons)])].filter((name) => name.includes(query.trim())).filter((name) => !replacedOnly || pack.icons[name]),
	);
	const replacedCount = $derived(Object.keys(pack.icons).length);

	async function addFiles(files: File[], forName?: string) {
		for (const file of files) {
			const name = forName ?? iconName(file.name);
			if (!name) continue;
			const previous = pack.icons[name];
			if (previous) URL.revokeObjectURL(previous.url);
			pack.icons[name] = await readFile(file, "image/png");
		}
	}

	function remove(name: string) {
		const entry = pack.icons[name];
		if (!entry) return;
		URL.revokeObjectURL(entry.url);
		delete pack.icons[name];
	}

	function droppedPngs(event: DragEvent): File[] {
		return [...(event.dataTransfer?.files ?? [])].filter((file) => PNG.test(file.name));
	}
</script>

<Details addon={pack} />

<Section title="Icons">
	<button
		class="builder-drop"
		class:over
		type="button"
		onclick={async () => addFiles(await pickFiles("image/png", true))}
		ondragover={(event) => {
			event.preventDefault();
			over = true;
		}}
		ondragleave={() => (over = false)}
		ondrop={(event) => {
			event.preventDefault();
			over = false;
			addFiles(droppedPngs(event));
		}}
	>
		Drop PNGs here, named like ic_mana_bell@3x.png, or click to choose files. Draw them at 3× for crisp icons.
	</button>
	<input class="builder-input" placeholder="Search icon names" bind:value={query} />
	<Field label="Replaced only"><input type="checkbox" bind:checked={replacedOnly} /></Field>
	<p class="builder-help">
		{replacedCount} of {ICON_NAMES.length} icons replaced{names.length > SHOWN_ICONS ? `; showing ${SHOWN_ICONS} of ${names.length}, search to narrow` : ""}.
	</p>
	<div class="icon-grid">
		{#each names.slice(0, SHOWN_ICONS) as name (name)}
			{@const entry = pack.icons[name]}
			<button
				class="icon-cell"
				class:replaced={Boolean(entry)}
				type="button"
				title={entry ? `${name}: click to replace, right-click to remove` : `${name}: click to add a PNG`}
				onclick={async () => addFiles(await pickFiles("image/png", false), name)}
				oncontextmenu={(event) => {
					if (!entry) return;
					event.preventDefault();
					remove(name);
				}}
				ondragover={(event) => event.preventDefault()}
				ondrop={(event) => {
					event.preventDefault();
					event.stopPropagation();
					const file = droppedPngs(event)[0];
					if (file) addFiles([file], name);
				}}
			>
				<Icon name={entry ? entry.url : name} size={28} />
				<span class="icon-cell-name">{name.replace(/^ic_(mana_)?/, "")}</span>
			</button>
		{/each}
	</div>
</Section>

<Section title="Aliases" help="Draw an icon you didn't replace with one you did.">
	<div class="builder-rows">
		{#each pack.aliases as alias, index (index)}
			<div class="builder-color-row">
				<input class="builder-input" list="icon-name-list" placeholder="icon to cover" bind:value={() => alias.name, (value) => (alias.name = value.trim())} />
				<span class="builder-arrow">→</span>
				<input class="builder-input" list="icon-name-list" placeholder="drawn with" bind:value={() => alias.target, (value) => (alias.target = value.trim())} />
				<button class="builder-remove" type="button" onclick={() => pack.aliases.splice(index, 1)}>×</button>
			</div>
		{/each}
	</div>
	<button class="builder-add" type="button" onclick={() => pack.aliases.push({ name: "", target: "" })}>Add alias</button>
	<datalist id="icon-name-list">
		{#each ICON_NAMES as name (name)}<option value={name}></option>{/each}
	</datalist>
</Section>
