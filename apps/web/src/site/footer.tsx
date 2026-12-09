import { Link } from "@tanstack/solid-router";
import { docLink } from "./doc-link";
import { DiscordIcon, GitHubIcon } from "~/ui/icons";
import { Brand } from "./brand";
import { links, version } from "./data";

export function Footer() {
	return (
		<footer class="site-footer">
			<div class="wrap">
				<div class="foot-top">
					<div class="foot-brand">
						<Brand />
						<p>Themes, plugins and more for Discord on iPhone and Android.</p>
						<div class="foot-social">
							<a href={links.github} aria-label="GitHub">
								<GitHubIcon />
							</a>
							<a href={links.discord} aria-label="Discord">
								<DiscordIcon />
							</a>
						</div>
					</div>
					<div class="foot-cols">
						<div>
							<h3>Product</h3>
							<ul>
								<li>
									<Link {...docLink("user", "installation")}>Install</Link>
								</li>
								<li>
									<Link to="/addons/plugins">Plugins</Link>
								</li>
								<li>
									<Link to="/addons/themes">Themes and packs</Link>
								</li>
								<li>
									<a href={links.releases}>Releases</a>
								</li>
							</ul>
						</div>
						<div>
							<h3>Developers</h3>
							<ul>
								<li>
									<Link {...docLink("developer", "first-plugin")}>Your first plugin</Link>
								</li>
								<li>
									<Link {...docLink("developer", "sandbox")}>Sandbox and signing</Link>
								</li>
								<li>
									<a href={links.playground}>Playground</a>
								</li>
							</ul>
						</div>
						<div>
							<h3>Project</h3>
							<ul>
								<li>
									<a href={links.github}>Source code</a>
								</li>
								<li>
									<a href={links.license}>AGPL-3.0 license</a>
								</li>
								<li>
									<Link to="/design">Design system</Link>
								</li>
							</ul>
						</div>
					</div>
				</div>
				<hr class="foot-sep" />
				<div class="foot-bottom">
					<p>© 2026 astral</p>
					<p>Beta · v{version}</p>
				</div>
			</div>
		</footer>
	);
}
