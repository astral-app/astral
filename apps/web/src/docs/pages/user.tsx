import { Callout, Code, DataTable, H2, LinkCards, Steps } from "../blocks";
import { CodeIcon, DownloadIcon, PaletteIcon, PlugIcon } from "~/ui/icons";
import { links, pluginCount } from "~/site/data";
import { docLink } from "~/site/doc-link";

export function Overview() {
	return (
		<>
			<p>
				astral is a client mod for the Discord app on iPhone, iPad and Android. It adds <strong>addons</strong> to Discord:{" "}
				{pluginCount} Lua plugins, themes, icon packs, emoji packs and fonts, all drawn by Discord's own components.
			</p>
			<Steps
				label="Getting started"
				items={[
					{ title: "Install astral", note: "Once" },
					{ title: "Find addons", note: "In the marketplace" },
					{ title: "Make it yours", note: "Turn them on and set them up" },
				]}
			/>
			<H2 id="concepts">Concepts</H2>
			<DataTable
				head={["Term", "What it means"]}
				rows={[
					["Plugin", "Adds a feature or changes how Discord works. Run as many as you like."],
					["Theme", "Recolours Discord: astral, Ember, Mana or Soft."],
					["Icon pack", "Replaces Discord's icons, like Liquid Glass."],
					["Emoji pack", "Replaces Discord's emoji, like Fluent."],
					["Font pack", "Changes the text Discord draws, like Avenir Next."],
					["Marketplace", "Where you browse and install addons. Every entry is signed."],
					["Developer mode", "Lets unsigned plugins run and turns on hot reload."],
				]}
			/>
			<H2 id="where-it-lives">Where it lives</H2>
			<p>Open Discord's settings. astral adds its own category with its plugins, design and marketplace pages.</p>
			<DataTable
				head={["Page", "What's there"]}
				rows={[
					["astral", "Updates, built-in features and options."],
					["Plugins", "Your plugins: search, sort, filter and turn them on or off."],
					["Design", "Your theme, icon pack, emoji pack and font."],
					["Marketplace", "Every published addon, by kind."],
				]}
			/>
			<H2 id="start-here">Start here</H2>
			<LinkCards
				cards={[
					{ link: docLink("user", "installation"), title: "Installation", body: "Get the right package for your phone.", icon: () => <DownloadIcon /> },
					{ link: { to: "/design" }, title: "Design system", body: "The look this site and astral's pages share.", icon: () => <PaletteIcon /> },
					{ link: docLink("developer", "first-plugin"), title: "Your first plugin", body: "Write one in the browser, no phone needed.", icon: () => <PlugIcon /> },
					{ link: docLink("developer", "sandbox"), title: "Sandbox and signing", body: "Why a plugin can't crash Discord.", icon: () => <CodeIcon /> },
				]}
			/>
			<Callout>
				Want to build an addon? Open the <strong>Developer</strong> tab at the top, or try the{" "}
				<a href={links.playground}>playground</a>.
			</Callout>
		</>
	);
}

export function Installation() {
	return (
		<>
			<Callout tone="warn">
				astral is in beta. Every release is versioned <Code>0.MINOR.PATCH</Code> until 1.0.
			</Callout>
			<H2 id="packages">Packages</H2>
			<p>Every package runs the same core, so jailed and jailbroken installs behave the same way.</p>
			<DataTable
				head={["Platform", "Package"]}
				rows={[
					["iOS, sideloaded", "Sideload IPA. Installs next to stock Discord."],
					[
						"iOS, jailbroken",
						<>
							<Code>.deb</Code> package: <Code>iphoneos-arm64</Code> (rootless), <Code>iphoneos-arm64e</Code> (roothide).
						</>,
					],
					["Android, with Xposed", "astral module, scoped to Discord in Vector."],
					[
						"Android, without root",
						<>
							Patched Discord APK (<Code>astral.apks</Code>).
						</>,
					],
				]}
			/>
			<H2 id="sources">Where to get it</H2>
			<DataTable
				head={["Source", "Use it for"]}
				rows={[
					[<a href={links.releases}>GitHub Releases</a>, "Every package, newest first."],
					[<Code>{links.altstore}</Code>, "An AltStore source, so updates arrive in AltStore."],
					[<Code>{links.apt}</Code>, "An APT repo for jailbroken package managers."],
				]}
			/>
			<H2 id="after-installing">After installing</H2>
			<Steps
				items={[
					{ title: "Open Discord", note: "astral loads with it" },
					{ title: "Open Settings", note: "Find the astral category" },
					{ title: "Visit the marketplace", note: "Install your first addon" },
				]}
			/>
		</>
	);
}
