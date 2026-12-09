import { Link, type LinkProps } from "@tanstack/solid-router";
import type { JSX } from "@solidjs/web";
import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle, DialogTrigger } from "@ui-sdk/solid/dialog";
import { createSignal, For } from "solid-js";
import { ExternalIcon, GitHubIcon, MenuIcon, XIcon } from "~/ui/icons";
import { links } from "./data";

export type NavEntry = { link: LinkProps; label: string; exact: boolean; icon: () => JSX.Element };

/**
 * The phone menu: the round menu button grows into a sheet holding every page, and shrinks back into
 * the button when it closes. The sheet's corner sits where the button was, and its close button takes the menu button's place.
 */
export function NavDrawer(props: { items: NavEntry[] }) {
	const [open, setOpen] = createSignal(false);
	// True from opening until the sheet has fully shrunk back: the sheet draws the button meanwhile, so the real one hides.
	const [covered, setCovered] = createSignal(false);
	let trigger!: HTMLButtonElement;
	// The sheet spans from the page's left edge to the menu button, its top right corner on the button wherever
	// the page has scrolled it. Measured from the left: a fixed box's right edge moves with the scrollbar gutter.
	const anchor = () => {
		const rect = trigger.getBoundingClientRect();
		const left = trigger.closest(".site-header-inner")?.querySelector(".brand")?.getBoundingClientRect().left ?? 16;
		const style = document.documentElement.style;
		style.setProperty("--drawer-top", `${Math.max(rect.top, 8)}px`);
		style.setProperty("--drawer-left", `${left}px`);
		style.setProperty("--drawer-width", `${rect.right - left}px`);
	};
	return (
		<Dialog
			open={open()}
			onOpenChange={(next) => {
				if (next) {
					anchor();
					setCovered(true);
				}
				setOpen(next);
			}}
			onOpenChangeComplete={(next) => {
				if (!next) setCovered(false);
			}}
		>
			<DialogTrigger ref={trigger} class="nav-menu" data-variant="icon" data-covered={covered() ? "" : undefined} aria-label="Menu">
				<MenuIcon />
			</DialogTrigger>
			<DialogBackdrop class="nav-drawer-backdrop" />
			<DialogContent class="nav-drawer" initialFocus="content">
				<div class="nav-drawer-head">
					<DialogTitle>Menu</DialogTitle>
					<DialogClose class="nav-drawer-close" data-variant="icon" aria-label="Close menu">
						<MenuIcon class="glyph-menu" />
						<XIcon class="glyph-x" />
					</DialogClose>
				</div>
				<nav class="nav-drawer-list" aria-label="Main">
					<For each={props.items}>
						{(item) => (
							<Link
								{...item.link}
								class="nav-drawer-link"
								activeOptions={{ exact: item.exact }}
								activeProps={{ "aria-current": "page" }}
								onClick={() => setOpen(false)}
							>
								<span class="nav-drawer-icon">{item.icon()}</span>
								{item.label}
							</Link>
						)}
					</For>
					<a class="nav-drawer-link" href={links.github}>
						<span class="nav-drawer-icon">
							<GitHubIcon />
						</span>
						GitHub
						<ExternalIcon class="nav-drawer-out" />
					</a>
				</nav>
			</DialogContent>
		</Dialog>
	);
}
