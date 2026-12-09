import { createFileRoute } from "@tanstack/solid-router";
import { Buttons, Choices, Fields, Overlays, Settings, TabsTile } from "~/showcase/sections";
import "~/showcase/showcase.css";

export const Route = createFileRoute("/design")({
	head: () => ({ meta: [{ title: "astral · design system" }] }),
	component: Design,
});

function Design() {
	return (
		<div class="wrap">
			<header class="design-hero">
				<p class="eyebrow">Design system</p>
				<h1>astral primitives</h1>
				<p>
					ui-sdk behaviours in Solid, dressed in Stardust Pop on the Nebula Glass sky. Every control below is keyboard and screen
					reader ready.
				</p>
			</header>
			<div class="sheet">
				<Buttons />
				<Choices />
				<TabsTile />
				<Settings />
				<Fields />
				<Overlays />
			</div>
		</div>
	);
}
