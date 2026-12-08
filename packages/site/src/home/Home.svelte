<script lang="ts">
	const SHOTS = [
		{ file: "settings", alt: "astral's settings category in Discord" },
		{ file: "plugins", alt: "The plugins page" },
		{ file: "marketplace", alt: "The marketplace" },
		{ file: "design", alt: "The design page with Liquid Glass icons" },
	];

	const LINKS = [
		{ href: "https://github.com/astral-app/astral/releases", label: "Download a release" },
		{ href: "https://astral.llc/app-repo.json", label: "AltStore source", detail: "astral.llc/app-repo.json" },
		{ href: "https://astral.llc/repo/", label: "APT repository", detail: "astral.llc/repo/" },
		{ href: "/playground/", label: "Plugin playground", detail: "astral.llc/playground/" },
		{ href: "/docs/", label: "Plugin SDK reference", detail: "astral.llc/docs/" },
		{ href: "https://github.com/astral-app/astral", label: "Source on GitHub" },
		{ href: "https://discord.astral.llc", label: "Discord server", detail: "discord.astral.llc" },
	];
</script>

<main>
	<img class="icon" src="/icon.png" alt="" />
	<h1>astral</h1>
	<p>A native client mod for Discord on iOS and Android, with Lua plugins.</p>
	<div class="shots">
		{#each SHOTS as { file, alt } (file)}<img src="/screenshots/{file}.webp" {alt} />{/each}
	</div>
	<ul>
		{#each LINKS as { href, label, detail } (href)}
			<li><a {href}>{label}{#if detail}&nbsp;<code>{detail}</code>{/if}</a></li>
		{/each}
	</ul>
</main>

<style>
	:global(:root) {
		color-scheme: light dark;
		--accent: #8b7cf6;
	}
	:global(body) {
		margin: 0;
		min-height: 100vh;
		display: grid;
		place-items: center;
		font: 16px/1.5 system-ui, sans-serif;
		background: Canvas;
		color: CanvasText;
	}
	main {
		max-width: 44rem;
		padding: 2rem;
		text-align: center;
	}
	.icon {
		width: 96px;
		height: 96px;
		border-radius: 22px;
	}
	.shots {
		display: flex;
		gap: 0.75rem;
		justify-content: center;
		margin: 0 0 2rem;
	}
	.shots img {
		width: 24%;
		height: auto;
	}
	h1 {
		margin: 1rem 0 0.25rem;
		font-size: 2rem;
	}
	p {
		margin: 0 0 1.5rem;
		opacity: 0.8;
	}
	ul {
		list-style: none;
		padding: 0;
		margin: 0;
		display: grid;
		gap: 0.5rem;
	}
	a {
		display: block;
		padding: 0.75rem 1rem;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, CanvasText 15%, transparent);
		color: inherit;
		text-decoration: none;
	}
	a:hover {
		border-color: var(--accent);
	}
	code {
		font-size: 0.85em;
		opacity: 0.7;
	}
	@media (max-width: 30rem) {
		.shots {
			flex-wrap: wrap;
		}
		.shots img {
			width: 46%;
		}
	}
</style>
