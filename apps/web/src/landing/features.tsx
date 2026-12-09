import type { JSX } from "@solidjs/web";
import { createSignal, For } from "solid-js";
import { CoreArt, SandboxArt, SpeedArt, ThemeArt } from "./feature-art";
import "./feature-art.css";
import "./features.css";

// `cargo bench -p astral-core --bench rewrite` on the build machine: a typical batch takes 14.4 µs,
// about a thousandth of a 60 Hz frame (16.7 ms). Rerun it before changing this claim.
const rewriteTime = "Instant";

type Feature = { art: () => JSX.Element; title: string; body: string };

const features: Feature[] = [
	{
		art: () => <SpeedArt timing={rewriteTime} />,
		title: "Just as fast",
		body: "Discord stays as smooth as ever.",
	},
	{
		art: SandboxArt,
		title: "Plugins can't crash Discord",
		body: "If a plugin breaks, astral turns it off.",
	},
	{
		art: ThemeArt,
		title: "Make it yours",
		body: "Colours, icons, emoji, fonts and plugins.",
	},
	{
		art: CoreArt,
		title: "iPhone and Android",
		body: "No jailbreak or root needed.",
	},
];

// One large stage and a list beside it. Each item's progress bar runs out, then the next one takes the stage.
function Spotlight() {
	const [active, setActive] = createSignal(0);
	return (
		<div class="spot">
			<div class="spot-list" role="tablist" aria-label="Features">
				<For each={features}>
					{(feature, i) => (
						<button
							type="button"
							role="tab"
							class="spot-item"
							aria-selected={active() === i() ? "true" : "false"}
							onClick={() => setActive(i())}
						>
							<h3>{feature.title}</h3>
							<p>{feature.body}</p>
							<span class="spot-progress" onAnimationEnd={() => setActive((i() + 1) % features.length)} />
						</button>
					)}
				</For>
			</div>
			<div class="spot-stage">
				<For each={features}>
					{(feature, i) => (
						<div class={{ "feature-art": true, "spot-scene": true, active: active() === i() }} aria-hidden="true">
							{feature.art()}
						</div>
					)}
				</For>
			</div>
		</div>
	);
}

export function Features() {
	return (
		<section class="features" aria-labelledby="features-title">
			<div class="wrap section-head">
				<p class="eyebrow">Why astral</p>
				<h2 id="features-title">Discord, the way you like it</h2>
			</div>
			<div class="wrap">
				<Spotlight />
			</div>
		</section>
	);
}
