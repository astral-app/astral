/// <reference types="vite/client" />
import type { JSX } from "@solidjs/web";
import { HeadContent, Outlet, Scripts, createRootRoute } from "@tanstack/solid-router";
import { Footer } from "~/site/footer";
import { Header } from "~/site/header";
import siteCss from "~/site/site.css?url";
import { Toaster } from "~/ui/toast";
import partsCss from "~/ui/styles/parts.css?url";
import tokensCss from "~/ui/styles/tokens.css?url";

const fonts =
	"https://fonts.googleapis.com/css2?family=Bricolage+Grotesque:opsz,wght@12..96,500;12..96,700;12..96,800&family=Figtree:wght@400;500;600;700&family=Fira+Code:wght@400;500&display=swap";

export const Route = createRootRoute({
	head: () => ({
		meta: [
			{ charset: "utf-8" },
			{ name: "viewport", content: "width=device-width, initial-scale=1" },
			{ title: "astral" },
		],
		links: [
			{ rel: "preconnect", href: "https://fonts.googleapis.com" },
			{ rel: "preconnect", href: "https://fonts.gstatic.com", crossorigin: "" },
			{ rel: "stylesheet", href: fonts },
			{ rel: "stylesheet", href: tokensCss },
			{ rel: "stylesheet", href: partsCss },
			{ rel: "stylesheet", href: siteCss },
		],
	}),
	shellComponent: RootDocument,
	component: SiteLayout,
});

function SiteLayout() {
	return (
		<div class="site">
			<div class="site-sky" aria-hidden="true">
				<div class="dust" />
			</div>
			<Header />
			<main class="site-main">
				<Outlet />
			</main>
			<Footer />
		</div>
	);
}

function RootDocument(props: { children: JSX.Element }) {
	return (
		<html lang="en">
			<head>
				<HeadContent />
			</head>
			<body>
				{props.children}
				<Toaster />
				<Scripts />
			</body>
		</html>
	);
}
