import type { JSX } from "@solidjs/web";
import { omit, onSettled } from "solid-js";

/**
 * A capsule of links where one pill marks the hovered link, or the current one at rest, and slides between them.
 * Links mark themselves current with `aria-current` (TanStack's `activeProps`); the pill follows that attribute,
 * so route changes move it too. Before hydration the current link draws its own pill.
 * With `followHover={false}` the pill stays on the current link and hover only brightens the text.
 */
export function SlidingNav(props: JSX.HTMLAttributes<HTMLElement> & { followHover?: boolean }) {
	const rest = omit(props, "children", "followHover");
	let nav!: HTMLElement;
	let pill!: HTMLSpanElement;

	onSettled(() => {
		let hovered: HTMLElement | null = null;
		const place = (animate: boolean) => {
			const item = hovered ?? nav.querySelector<HTMLElement>("[aria-current]");
			pill.toggleAttribute("data-visible", item !== null);
			if (!item) return;
			pill.toggleAttribute("data-instant", !animate);
			pill.style.setProperty("--pill-x", `${item.offsetLeft}px`);
			pill.style.setProperty("--pill-y", `${item.offsetTop}px`);
			pill.style.setProperty("--pill-w", `${item.offsetWidth}px`);
			pill.style.setProperty("--pill-h", `${item.offsetHeight}px`);
		};
		const over = (event: PointerEvent) => {
			if (event.pointerType === "touch" || props.followHover === false) return;
			const item = (event.target as Element).closest<HTMLElement>(".nav-item");
			if (!item || item === hovered || !nav.contains(item)) return;
			hovered = item;
			place(true);
		};
		const leave = () => {
			hovered = null;
			place(true);
		};
		place(false);
		nav.toggleAttribute("data-ready", true);
		nav.addEventListener("pointerover", over);
		nav.addEventListener("pointerleave", leave);
		const current = new MutationObserver(() => place(true));
		current.observe(nav, { subtree: true, attributeFilter: ["aria-current"] });
		const size = new ResizeObserver(() => place(false));
		size.observe(nav);
		return () => {
			nav.removeEventListener("pointerover", over);
			nav.removeEventListener("pointerleave", leave);
			current.disconnect();
			size.disconnect();
		};
	});

	return (
		<nav {...rest} ref={nav}>
			<span class="nav-pill" ref={pill} aria-hidden="true" />
			{props.children}
		</nav>
	);
}
