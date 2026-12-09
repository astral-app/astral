import { Link } from "@tanstack/solid-router";
import type { JSX } from "@solidjs/web";
import { For, Match, Switch } from "solid-js";
import { featured } from "~/addons/catalog";
import { AddonGlyph } from "~/addons/card";
import { assets, platforms } from "~/site/data";
import { docLink } from "~/site/doc-link";
import { Tabs, TabsList, TabsPanel, TabsTab } from "~/ui";
import { ArrowRightIcon, DiscordIcon, DownloadIcon } from "~/ui/icons";
import "./install.css";

export const installVariants = [
	{ key: "pair", label: "Side by side" },
	{ key: "steps", label: "Three steps" },
	{ key: "chooser", label: "Chooser" },
] as const;
export type InstallVariant = (typeof installVariants)[number]["key"];

type Option = { title: string; detail: string; tag: string };
// The first option is the one most people want; the second is for jailbroken or rooted phones.
const phones: { os: "ios" | "android"; name: string; options: Option[] }[] = [
	{ os: "ios", name: "iPhone", options: platforms.ios },
	{ os: "android", name: "Android", options: platforms.android },
];
const guide = docLink("user", "installation");

/** A home screen with astral's icon beside Discord's: the app sits next to the one you have. */
function PhoneArt(props: { os: "ios" | "android" }) {
	return (
		<div class="phone-art" data-os={props.os} aria-hidden="true">
			<div class="pa-screen">
				<span class="pa-camera" />
				<div class="pa-apps">
					<For each={Array.from({ length: 6 })}>{() => <i />}</For>
					<i class="pa-discord">
						<DiscordIcon />
					</i>
					<i class="pa-astral">
						<img src={assets.logo} alt="" />
					</i>
					<For each={Array.from({ length: 12 })}>{() => <i />}</For>
				</div>
			</div>
		</div>
	);
}

const Head = (props: { title: string; body: string }) => (
	<div class="section-head">
		<p class="eyebrow">Install</p>
		<h2>{props.title}</h2>
		<p>{props.body}</p>
	</div>
);

const Other = (props: { option: Option }) => (
	<p class="inst-other">
		<span class="plat-tag">{props.option.tag}</span>
		<span>
			<strong>{props.option.title}.</strong> {props.option.detail}
		</span>
	</p>
);

// Both phones at once, each with its picture, the usual way in, and the other way below it.
function Pair() {
	return (
		<>
			<Head title="Pick your phone, keep your Discord" body="astral is in beta and free. Most people are set up in a few minutes." />
			<div class="pair">
				<For each={phones}>
					{(phone) => (
						<article class="pair-card">
							<div class="pair-stage">
								<PhoneArt os={phone.os} />
							</div>
							<div class="pair-body">
								<h3>{phone.name}</h3>
								<p>{phone.options[0].detail}</p>
								<Link {...guide} data-variant="primary" class="pair-cta">
									<DownloadIcon />
									<span>Install on {phone.name}</span>
								</Link>
								<Other option={phone.options[1]} />
							</div>
						</article>
					)}
				</For>
			</div>
		</>
	);
}

const steps: { title: string; body: string; art: () => JSX.Element }[] = [
	{ title: "Get astral", body: "Add it to your iPhone or Android phone. It sits next to Discord.", art: () => <PhoneArt os="ios" /> },
	{
		title: "Open Discord",
		body: "astral loads with it. Everything you know stays where it was.",
		art: () => (
			<div class="step-chat" aria-hidden="true">
				<span class="bubble">hey, new look?</span>
				<span class="bubble me">astral ✨</span>
				<span class="bubble">so good</span>
			</div>
		),
	},
	{
		title: "Turn on what you like",
		body: "Pick plugins and themes from the marketplace in Settings.",
		art: () => (
			<div class="step-toggles" aria-hidden="true">
				<For each={featured.slice(0, 3)}>
					{(addon, i) => (
						<span class="toggle-row">
							<AddonGlyph addon={addon} />
							<b>{addon.name}</b>
							<i data-on={i() !== 1 ? "" : undefined} />
						</span>
					)}
				</For>
			</div>
		),
	},
];

// What happens, in three plain steps with a picture each, and the two buttons that start it.
function Steps() {
	return (
		<>
			<Head title="Set up in three steps" body="astral is in beta and free. No computer skills needed." />
			<ol class="steps">
				<For each={steps}>
					{(step, i) => (
						<li class="step">
							<div class="step-stage">{step.art()}</div>
							<span class="step-num">{i() + 1}</span>
							<h3>{step.title}</h3>
							<p>{step.body}</p>
						</li>
					)}
				</For>
			</ol>
			<div class="steps-actions">
				<For each={phones}>
					{(phone, i) => (
						<Link {...guide} data-variant={i() === 0 ? "primary" : "secondary"} data-size="lg">
							<DownloadIcon />
							<span>Install on {phone.name}</span>
						</Link>
					)}
				</For>
			</div>
			<p class="steps-note">Jailbroken or rooted? There's a package for that too, in the guide.</p>
		</>
	);
}

// One phone at a time: switch between them, and the picture and the ways to install follow.
function Chooser() {
	return (
		<>
			<Head title="Pick your phone, keep your Discord" body="astral is in beta and free. Choose your phone to see how." />
			<Tabs defaultValue="ios" class="chooser">
				<TabsList aria-label="Phone">
					<For each={phones}>{(phone) => <TabsTab value={phone.os}>{phone.name}</TabsTab>}</For>
				</TabsList>
				<For each={phones}>
					{(phone) => (
						<TabsPanel value={phone.os} class="chooser-panel" data-os={phone.os}>
							<div class="chooser-stage">
								<PhoneArt os={phone.os} />
							</div>
							<div class="chooser-body">
								<For each={phone.options}>
									{(option, i) => (
										<div class="chooser-option" data-main={i() === 0 ? "" : undefined}>
											<div class="plat-head">
												<h3>{option.title}</h3>
												<span class="plat-tag">{i() === 0 ? "Most people" : option.tag}</span>
											</div>
											<p>{option.detail}</p>
										</div>
									)}
								</For>
								<Link {...guide} data-variant="primary" class="chooser-cta">
									<span>Step-by-step guide</span>
									<ArrowRightIcon />
								</Link>
							</div>
						</TabsPanel>
					)}
				</For>
			</Tabs>
		</>
	);
}

export function InstallBand(props: { variant: InstallVariant }) {
	return (
		<section class="install wrap" data-look={props.variant}>
			<Switch>
				<Match when={props.variant === "pair"}>
					<Pair />
				</Match>
				<Match when={props.variant === "steps"}>
					<Steps />
				</Match>
				<Match when={props.variant === "chooser"}>
					<Chooser />
				</Match>
			</Switch>
		</section>
	);
}
