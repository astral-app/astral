<script lang="ts">
	import Details from "./Details.svelte";
	import Section from "./Section.svelte";
	import { FONT_FACES, PREVIEW_FAMILY, SYSTEM_FONTS, type FaceName, type FontPack } from "./font-pack.ts";
	import { pickFiles, readFile } from "./icon-pack.ts";

	let { pack }: { pack: FontPack } = $props();

	async function toggleFile(face: FaceName) {
		const current = pack.faces[face];
		if (current.file) {
			URL.revokeObjectURL(current.file.url);
			pack.faces[face] = { name: "", file: null };
			return;
		}
		const [file] = await pickFiles(".ttf,.otf,font/ttf,font/otf", false);
		if (!file) return;
		const packed = await readFile(file, file.type || "font/ttf");
		pack.faces[face] = { name: "", file: { ...packed, name: file.name.replace(/[^\w.-]/g, "_") } };
	}
</script>

<datalist id="system-font-list">
	{#each SYSTEM_FONTS as name (name)}<option value={name}></option>{/each}
</datalist>

<Details addon={pack} />

<Section title="Faces" help="Give each weight a font installed on iOS by its PostScript name, or upload a .ttf or .otf to ship it in the pack. Weights you leave empty stay Discord's.">
	{#each FONT_FACES as { face, label, weight } (face)}
		{@const current = pack.faces[face]}
		<div class="font-face-row">
			<div class="font-face-top">
				<span class="builder-label">{label} ({weight})</span>
				<input
					class="builder-input"
					list="system-font-list"
					placeholder="PostScript name"
					disabled={Boolean(current.file)}
					value={current.file ? current.file.name : current.name}
					oninput={(event) => (pack.faces[face] = { name: event.currentTarget.value.trim(), file: null })}
				/>
				<button class="builder-add" type="button" onclick={() => toggleFile(face)}>{current.file ? "Remove file" : "Upload"}</button>
			</div>
			<span class="font-sample" style:font-family={`"${PREVIEW_FAMILY}", system-ui, sans-serif`} style:font-weight={String(weight)}>The quick brown fox</span>
		</div>
	{/each}
</Section>
