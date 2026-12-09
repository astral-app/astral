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
		color-scheme: dark;
	}
	:global(body) {
		margin: 0;
		min-height: 100vh;
		display: grid;
		place-items: center;
		font: 16px/1.5 "gg sans", system-ui, -apple-system, sans-serif;
		color: rgba(255, 255, 255, 0.94);
		background: #0a0a0d;
	}
	:global(body)::before {
		content: "";
		position: fixed;
		inset: 0;
		z-index: -1;
		pointer-events: none;
		background:
			radial-gradient(60vw 50vh at 8% 0%, rgba(124, 108, 242, 0.5), transparent 70%),
			radial-gradient(50vw 50vh at 100% 30%, rgba(56, 189, 248, 0.3), transparent 70%),
			radial-gradient(70vw 60vh at 50% 110%, rgba(236, 72, 153, 0.3), transparent 70%);
		will-change: transform;
	}
	main {
		max-width: 44rem;
		margin: 2rem 1rem;
		padding: 2.5rem 2rem;
		text-align: center;
		border-radius: 32px;
		background: linear-gradient(180deg, rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0) 50%), rgba(22, 22, 28, 0.72);
		box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14), inset 0 1px 0 rgba(255, 255, 255, 0.24), 0 30px 80px rgba(0, 0, 0, 0.4);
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
		border-radius: 14px;
	}
	h1 {
		margin: 1rem 0 0.25rem;
		font-size: 2.25rem;
		letter-spacing: -0.02em;
	}
	p {
		margin: 0 0 1.5rem;
		color: rgba(235, 235, 245, 0.65);
	}
	ul {
		list-style: none;
		padding: 0;
		margin: 0;
		display: grid;
		gap: 0.6rem;
	}
	a {
		display: block;
		background: rgba(255, 255, 255, 0.07);
		transition: background 0.2s;
		padding: 0.8rem 1.1rem;
		border-radius: 999px;
		box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
		color: inherit;
		font-weight: 500;
		text-decoration: none;
	}
	a:hover {
		background: rgba(255, 255, 255, 0.13);
	}
	code {
		font-size: 0.85em;
		color: rgba(235, 235, 245, 0.55);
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
