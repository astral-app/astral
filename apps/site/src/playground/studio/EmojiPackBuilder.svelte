<script lang="ts">
	import Details from "./Details.svelte";
	import Field from "./Field.svelte";
	import Section from "./Section.svelte";
	import { CODEPOINTS, emojiUrl, isTemplate, SAMPLE_EMOJI, type EmojiPack } from "./emoji-pack.ts";

	let { pack }: { pack: EmojiPack } = $props();
</script>

<Details addon={pack} />

<Section title="Images" help={`Discord asks the pack for every emoji by its codepoints, lowercase and joined with dashes. Put ${CODEPOINTS} where they go in the URL.`}>
	<Field label="Static URL"><input class="builder-input" class:invalid={pack.static !== "" && !isTemplate(pack.static)} placeholder={`https://…/${CODEPOINTS}.png`} bind:value={() => pack.static, (value) => (pack.static = value.trim())} /></Field>
	<Field label="Animated URL"><input class="builder-input" class:invalid={pack.animated !== "" && !isTemplate(pack.animated)} placeholder={`https://…/${CODEPOINTS}.webp (optional)`} bind:value={() => pack.animated, (value) => (pack.animated = value.trim())} /></Field>
</Section>

<Section title="Preview" help="The phone's chat runs Discord's real screen through astral's emoji rewrite with this pack.">
	<div class="emoji-grid">
		{#each SAMPLE_EMOJI as { glyph, codepoints } (codepoints)}
			<div class="emoji-cell" title={codepoints}>
				{#if emojiUrl(pack.static, codepoints)}<img src={emojiUrl(pack.static, codepoints)} alt={glyph} />{:else}<span>{glyph}</span>{/if}
			</div>
		{/each}
	</div>
</Section>

<style>
	.emoji-grid {
		display: grid;
		grid-template-columns: repeat(6, 1fr);
		gap: 8px;
	}

	.emoji-cell {
		display: grid;
		place-items: center;
		aspect-ratio: 1;
		border-radius: 8px;
		background: rgba(255, 255, 255, 0.04);
		font-size: 28px;
	}

	.emoji-cell img {
		width: 36px;
		height: 36px;
		object-fit: contain;
	}

	.invalid {
		border-color: #f23f43;
	}
</style>
