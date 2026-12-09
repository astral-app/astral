import { createFileRoute, redirect } from "@tanstack/solid-router";

/** `/addons` opens its first tab, Plugins. */
export const Route = createFileRoute("/addons/")({
	beforeLoad: () => {
		throw redirect({ to: "/addons/plugins" });
	},
});
