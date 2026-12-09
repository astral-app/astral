import type { JSX } from "@solidjs/web";
import { For } from "solid-js";
import { DiscordIcon, SparkleIcon } from "~/ui/icons";

// Small looping illustrations for the landing bento. Pure markup and CSS (feature-art.css); the
// resting styles are the finished frame, so reduced motion shows a still picture.

const n = (i: number) => ({ "--i": i }) as JSX.CSSProperties;

const lane = (rewritten?: boolean) => (
	<span class="fa-lane" data-rewritten={rewritten ? "" : undefined}>
		<For each={[0, 1, 2]}>
			{(i) => (
				<span class="fa-run" style={n(i)}>
					<span class="fa-batch" />
				</span>
			)}
		</For>
	</span>
);

// UI batches leave Discord, pass through astral's rewriter without slowing and reach the screen recoloured.
export function SpeedArt(props: { timing: string }) {
	return (
		<div class="art-speed">
			<span class="fa-node" data-c="indigo">
				<span class="fa-node-tile">
					<DiscordIcon />
				</span>
				<small>Discord</small>
			</span>
			{lane()}
			<span class="fa-node">
				<span class="fa-node-tile fa-astral">
					<SparkleIcon />
				</span>
				<small class="fa-timing">{props.timing}</small>
			</span>
			{lane(true)}
			<span class="fa-node" data-c="orchid">
				<span class="fa-node-tile fa-screen-mini">
					<For each={[0, 1, 2]}>{(i) => <span class="fa-bar" style={n(i)} />}</For>
				</span>
				<small>Screen</small>
			</span>
		</div>
	);
}

// Three plugins, each bouncing inside its own box. The middle one fails and only its box resets.
export function SandboxArt() {
	return (
		<div class="art-sandbox">
			<For each={[0, 1, 2]}>
				{(box) => (
					<span class="fa-box" style={n(box)}>
						<span class="fa-bx">
							<span class="fa-by">
								<span class="fa-ball" />
							</span>
						</span>
						<span class="fa-meter" />
					</span>
				)}
			</For>
		</div>
	);
}

// A small Discord screen cycling through themes: colours, corner radii and the font all change.
export function ThemeArt() {
	return (
		<div class="art-theme">
			<span class="fa-app">
				<span class="fa-app-head">
					<span class="fa-app-title" />
					<span class="fa-font">Aa</span>
				</span>
				<For each={[0, 1, 2]}>
					{(row) => (
						<span class="fa-row" style={n(row)}>
							<span class="fa-dot" />
							<span class="fa-bubble" />
						</span>
					)}
				</For>
				<span class="fa-composer" />
			</span>
			<span class="fa-picker">
				<span class="fa-picked" />
				<For each={["violet", "pink", "indigo", "orchid"]}>{(tone) => <span class="fa-pick" data-tone={tone} />}</For>
			</span>
		</div>
	);
}

// One core feeding every install on both platforms.
export function CoreArt() {
	const phone = (os: string, label: string) => (
		<span class="fa-phone" data-os={os}>
			<span class="fa-screen">
				<For each={[0, 1, 2]}>{(i) => <span class="fa-bar" style={n(i)} />}</For>
			</span>
			<span class="fa-installs">
				<small>{label}</small>
			</span>
		</span>
	);
	return (
		<div class="art-core">
			{phone("iOS", "iPhone")}
			<span class="fa-wire" data-dir="left" />
			<span class="fa-core">
				<SparkleIcon />
			</span>
			<span class="fa-wire" />
			{phone("Android", "Android")}
		</div>
	);
}
