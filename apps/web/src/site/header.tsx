import { Link } from "@tanstack/solid-router";
import { For } from "solid-js";
import { SlidingNav } from "~/ui/sliding-nav";
import { BookIcon, DownloadIcon, GitHubIcon, GridIcon, HomeIcon, PaletteIcon } from "~/ui/icons";
import { Brand } from "./brand";
import { links } from "./data";
import { docLink } from "./doc-link";
import { type NavEntry, NavDrawer } from "./nav-drawer";

const nav: NavEntry[] = [
	{ link: { to: "/" }, label: "Home", exact: true, icon: () => <HomeIcon /> },
	{ link: { to: "/addons" }, label: "Addons", exact: false, icon: () => <GridIcon /> },
	{ link: docLink("user", "installation"), label: "Install", exact: true, icon: () => <DownloadIcon /> },
	{ link: { to: "/docs" }, label: "Docs", exact: false, icon: () => <BookIcon /> },
	{ link: { to: "/design" }, label: "Design", exact: true, icon: () => <PaletteIcon /> },
];

export function Header() {
	return (
		<header class="site-header">
			<div class="site-header-inner">
				<Brand />
				<SlidingNav class="nav-seg" aria-label="Main" followHover={false}>
					<For each={nav}>
						{(item) => (
							<Link
								{...item.link}
								class="nav-item"
								activeOptions={{ exact: item.exact }}
								activeProps={{ "aria-current": "page" }}
							>
								{item.label}
							</Link>
						)}
					</For>
				</SlidingNav>
				<div class="nav-actions">
					<a class="nav-gh" href={links.github} data-variant="primary" data-size="sm">
						<GitHubIcon />
						<span>GitHub</span>
					</a>
					<NavDrawer items={nav} />
				</div>
			</div>
		</header>
	);
}
