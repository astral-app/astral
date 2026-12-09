import { createFileRoute } from "@tanstack/solid-router";
import { DevBand } from "~/landing/devband";
import { Features } from "~/landing/features";
import { Hero } from "~/landing/hero";
import { InstallBand, installVariants } from "~/landing/install";
import { PluginShelf, shelfVariants } from "~/landing/plugins";
import { useVariant, VariantPicker } from "~/landing/variant-picker";
import "~/landing/landing.css";

export const Route = createFileRoute("/")({
	head: () => ({ meta: [{ title: "astral · make Discord feel like yours" }] }),
	component: Landing,
});

function Landing() {
	const [shelf, pickShelf] = useVariant("shelf", shelfVariants);
	const [install, pickInstall] = useVariant("install", installVariants);
	return (
		<>
			<Hero />
			<Features />
			<PluginShelf variant={shelfVariants[shelf()].key} />
			<InstallBand variant={installVariants[install()].key} />
			<DevBand />
			<div class="variant-pickers">
				<VariantPicker label="Plugins" options={shelfVariants} index={shelf()} onPick={pickShelf} />
				<VariantPicker label="Install" options={installVariants} index={install()} onPick={pickInstall} />
			</div>
		</>
	);
}
