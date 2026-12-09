import { Link } from "@tanstack/solid-router";
import { docLink } from "~/site/doc-link";
import { assets, pluginCount } from "~/site/data";
import { DownloadIcon, GridIcon, PaletteIcon, PlugIcon, SmileIcon } from "~/ui/icons";

export function Hero() {
	return (
		<section class="hero">
			<div class="wrap hero-inner">
				<h1 class="hero-tag">
					Make Discord feel like <span class="pill">yours</span>
				</h1>
				<p class="hero-sub">{pluginCount} plugins, themes and packs for Discord on iOS and Android.</p>
				<div class="hero-actions">
					<Link {...docLink("user", "installation")} data-variant="primary" data-size="lg">
						<DownloadIcon />
						<span>Install</span>
					</Link>
					<Link to="/addons/plugins" data-variant="secondary" data-size="lg">
						Browse addons
					</Link>
				</div>
			</div>
			<div class="showcase" aria-hidden="true">
				<img class="phone phone-left" src={assets.settingsShot} alt="" width="640" height="1307" />
				<img class="phone phone-center" src={assets.pluginsShot} alt="" width="640" height="1307" />
				<img class="phone phone-right" src={assets.marketplaceShot} alt="" width="640" height="1307" />
				<div class="floaters">
					<span>
						<PlugIcon />
						Lua plugins
					</span>
					<span>
						<PaletteIcon />
						Themes
					</span>
					<span>
						<GridIcon />
						Icon packs
					</span>
					<span>
						<SmileIcon />
						Emoji packs
					</span>
				</div>
			</div>
		</section>
	);
}
