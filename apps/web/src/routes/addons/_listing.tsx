import { Link, Outlet, createFileRoute } from "@tanstack/solid-router";
import { For } from "solid-js";
import { tabs } from "~/addons/catalog";
import { SlidingNav } from "~/ui/sliding-nav";
import "~/addons/addons.css";

export const Route = createFileRoute("/addons/_listing")({
	component: AddonsLayout,
});

function AddonsLayout() {
	return (
		<div class="wrap addons">
			{/* The site nav's own control, so the addon tabs read as one more level of it. */}
			<SlidingNav class="nav-seg addon-tabs" aria-label="Addons" followHover={false}>
				<For each={tabs}>
					{(tab) => (
						<Link to={tab.path} class="nav-item" activeProps={{ "aria-current": "page" }}>
							{tab.label}
						</Link>
					)}
				</For>
			</SlidingNav>
			<Outlet />
		</div>
	);
}
