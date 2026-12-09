import type { JSX } from "@solidjs/web";
import { FirstPlugin, Sandbox } from "./pages/developer";
import { Installation, Overview } from "./pages/user";

export type DocPage = {
	section: "user" | "developer";
	slug: string;
	group: string;
	title: string;
	lede: string;
	/** The page's H2s, in order, for "On this page". */
	toc: { id: string; title: string }[];
	body: () => JSX.Element;
};

export const sections = [
	{ key: "user", label: "User", home: "overview" },
	{ key: "developer", label: "Developer", home: "first-plugin" },
] as const;

export const pages: DocPage[] = [
	{
		section: "user",
		slug: "overview",
		group: "User guide",
		title: "Overview",
		lede: "What astral is and where to start.",
		toc: [
			{ id: "concepts", title: "Concepts" },
			{ id: "where-it-lives", title: "Where it lives" },
			{ id: "start-here", title: "Start here" },
		],
		body: Overview,
	},
	{
		section: "user",
		slug: "installation",
		group: "User guide",
		title: "Installation",
		lede: "Get the right package for your phone.",
		toc: [
			{ id: "packages", title: "Packages" },
			{ id: "sources", title: "Where to get it" },
			{ id: "after-installing", title: "After installing" },
		],
		body: Installation,
	},
	{
		section: "developer",
		slug: "first-plugin",
		group: "Plugins",
		title: "Your first plugin",
		lede: "Write a plugin in the browser, then run it on your phone.",
		toc: [
			{ id: "playground", title: "Start in the playground" },
			{ id: "on-a-device", title: "On a device" },
			{ id: "async", title: "Waiting on things" },
		],
		body: FirstPlugin,
	},
	{
		section: "developer",
		slug: "sandbox",
		group: "Plugins",
		title: "Sandbox and signing",
		lede: "What a plugin can do, and how astral checks it.",
		toc: [
			{ id: "limits", title: "Limits" },
			{ id: "package", title: "Package layout" },
			{ id: "signing", title: "Signing" },
		],
		body: Sandbox,
	},
];

export const findPage = (section: string, slug: string) => pages.find((page) => page.section === section && page.slug === slug);
export const pagePath = (page: DocPage) => `/docs/${page.section}/${page.slug}`;
