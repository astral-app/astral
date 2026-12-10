import { HeadContent, Outlet, Scripts, createRootRoute, useLocation } from '@tanstack/solid-router';
/// <reference types="vite/client" />
import type { JSX } from '@solidjs/web';
import { Show } from 'solid-js';

import tokensCss from '~/ui/styles/tokens.css?url';
import { fonts, preloadFont } from '~/site/fonts';
import fontsCss from '~/ui/styles/fonts.css?url';
import partsCss from '~/ui/styles/parts.css?url';
import siteCss from '~/site/site.css?url';
import { Footer } from '~/site/footer';
import { Header } from '~/site/header';
import { assets } from '~/site/data';
import { Toaster } from '~/ui/toast';

export const Route = createRootRoute({
	head: () => ({
		meta: [
			{ charset: 'utf-8' },
			// viewport-fit=cover: without it iOS 26 Safari stops the page at the safe area and paints a solid bar under its toolbar.
			{
				name: 'viewport',
				content: 'width=device-width, initial-scale=1, viewport-fit=cover',
			},
			{ title: 'astral' },
		],
		links: [
			{ rel: 'icon', type: 'image/svg+xml', href: assets.logo },
			preloadFont(fonts.body),
			preloadFont(fonts.display),
			{ rel: 'stylesheet', href: fontsCss },
			{ rel: 'stylesheet', href: tokensCss },
			{ rel: 'stylesheet', href: partsCss },
			{ rel: 'stylesheet', href: siteCss },
		],
	}),
	shellComponent: RootDocument,
	component: SiteLayout,
});

function SiteLayout() {
	const location = useLocation();
	// App pages fill the whole window and bring their own bar: no sky, header or footer around them.
	const app = () => location().pathname.startsWith('/playground');

	return (
		<div class='site' data-app={app() ? '' : undefined}>
			<Show when={!app()}>
				<div class='site-sky' aria-hidden='true'>
					<div class='dust' />
				</div>
				<Header />
			</Show>
			<main class='site-main'>
				<Outlet />
			</main>
			<Show when={!app()}>
				<Footer />
			</Show>
		</div>
	);
}

type RootDocumentProps = { children: JSX.Element };

function RootDocument(props: RootDocumentProps) {
	return (
		<html lang='en'>
			<head>
				<HeadContent />
			</head>
			<body>
				{props.children}
				<Toaster />
				<div class='toolbar-tint' aria-hidden='true' />
				<Scripts />
			</body>
		</html>
	);
}
