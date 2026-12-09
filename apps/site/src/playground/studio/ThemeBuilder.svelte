<script lang="ts">
	import { argbHex, parseArgb, tokenNamed, type Palette } from "../colors.ts";
	import { SURFACES, type Theme } from "../theme.ts";
	import ColorInput from "./ColorInput.svelte";
	import Details from "./Details.svelte";
	import Field from "./Field.svelte";
	import Range from "./Range.svelte";
	import Section from "./Section.svelte";
	import Swatch from "./Swatch.svelte";

	let { theme, palette }: { theme: Theme; palette: Palette } = $props();

	const QUICK_TOKENS = ["BRAND_500", "TEXT_DEFAULT", "TEXT_STRONG", "TEXT_MUTED", "TEXT_LINK", "BACKGROUND_BASE_LOWER", "BACKGROUND_BASE_LOW", "BACKGROUND_SURFACE_HIGH", "STATUS_POSITIVE", "STATUS_DANGER", "MENTION_BACKGROUND"];

	const tokenNames = $derived([...new Set([...Object.keys(palette.tokens), ...Object.keys(palette.raw)])]);

	function tokenName(argb: string): string | undefined {
		const upper = argb.toUpperCase();
		for (const name of QUICK_TOKENS) if (tokenNamed(palette, name) === upper) return name;
		return Object.entries(palette.tokens).find(([, value]) => value === upper)?.[0] ?? Object.entries(palette.raw).find(([, value]) => value === upper)?.[0];
	}

	function resolveToken(text: string): string | undefined {
		const trimmed = text.trim();
		return tokenNamed(palette, trimmed) ?? (parseArgb(trimmed) ? trimmed.toUpperCase() : undefined);
	}

	function setAlpha(index: number, alpha: number) {
		const color = parseArgb(theme.colors[index].to);
		if (color) theme.colors[index].to = argbHex({ ...color, a: alpha * 255 });
	}

	function addQuick(name: string) {
		const from = tokenNamed(palette, name);
		if (from && !theme.colors.some((entry) => entry.from === from)) theme.colors.push({ from, to: from });
	}
</script>

<datalist id="theme-token-list">
	{#each tokenNames as name (name)}<option value={name}></option>{/each}
</datalist>

<Details addon={theme} />

<Section title="Colours" help="Pick a Discord token, then the colour it should become. Every view Discord draws with that colour changes.">
	<div class="builder-rows">
		{#each theme.colors as entry, index (index)}
			<div class="builder-color-row">
				<Swatch argb={entry.from} />
				<input
					class="builder-input"
					list="theme-token-list"
					placeholder="Token or AARRGGBB"
					value={tokenName(entry.from) ?? entry.from}
					oninput={(event) => {
						const resolved = resolveToken(event.currentTarget.value);
						if (resolved) entry.from = resolved;
					}}
				/>
				<span class="builder-arrow">→</span>
				<ColorInput value={entry.to} keepAlpha change={(value) => (entry.to = value)} />
				<Range bind:value={() => (parseArgb(entry.to)?.a ?? 255) / 255, (alpha) => setAlpha(index, alpha)} />
				<button class="builder-remove" type="button" title="Remove" onclick={() => theme.colors.splice(index, 1)}>×</button>
			</div>
		{/each}
	</div>
	<button class="builder-add" type="button" onclick={() => theme.colors.push({ from: tokenNamed(palette, "BRAND_500") ?? "FF5865F2", to: "FFF97316" })}>Add colour</button>
	<div class="builder-chips">
		{#each QUICK_TOKENS as name (name)}
			<button class="builder-chip" type="button" onclick={() => addQuick(name)}><Swatch argb={tokenNamed(palette, name)} />{name.toLowerCase().replace(/_/g, " ")}</button>
		{/each}
	</div>
</Section>

<Section title="Background">
	<div class="builder-rows">
		{#each theme.gradient as stop, index (index)}
			<div class="builder-color-row">
				<ColorInput value={stop} change={(value) => (theme.gradient[index] = value)} />
				<span class="builder-label">Stop {index + 1}</span>
				<button class="builder-remove" type="button" onclick={() => theme.gradient.splice(index, 1)}>×</button>
			</div>
		{/each}
	</div>
	<button class="builder-add" type="button" onclick={() => theme.gradient.push(theme.gradient.at(-1) ?? "#1A0C08")}>Add gradient stop</button>
	<Field label="Image URL"><input class="builder-input" placeholder="https://…" bind:value={() => theme.image, (value) => (theme.image = value.trim())} /></Field>
	<Field label="Lottie animation URL"><input class="builder-input" placeholder="https://….json" bind:value={() => theme.animation, (value) => (theme.animation = value.trim())} /></Field>
	<Field label="Image opacity"><Range bind:value={theme.opacity} /></Field>
</Section>

<Section title="Tint">
	<Field label="Tint Discord's greys">
		<input type="checkbox" bind:checked={() => Boolean(theme.tint.color), (on) => (theme.tint.color = on ? "#F97316" : "")} />
	</Field>
	{#if theme.tint.color}
		<Field label="Colour"><ColorInput value={theme.tint.color} change={(value) => (theme.tint.color = value)} /></Field>
		<Field label="Saturation"><Range bind:value={theme.tint.saturation} /></Field>
		<Field label="Neutral"><Range bind:value={theme.tint.neutral} /></Field>
		{#each SURFACES as name (name)}
			{@const surface = theme.surfaces[name]}
			<div class="builder-surface">
				<Field label="Own tint for {name}">
					<input type="checkbox" bind:checked={() => Boolean(surface.color), (on) => (theme.surfaces[name] = { color: on ? "#FFEDD5" : "", saturation: 0.4 })} />
				</Field>
				{#if surface.color}
					<ColorInput value={surface.color} change={(value) => (surface.color = value)} />
					<Range bind:value={surface.saturation} />
				{/if}
			</div>
		{/each}
	{/if}
</Section>

<Section title="Scale">
	<Field label="Corner radius"><Range bind:value={theme.radius} min={0} max={2} /></Field>
	<Field label="Font size"><Range bind:value={theme.font} min={0.8} max={1.4} /></Field>
</Section>
