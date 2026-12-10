import displayFont from '@fontsource-variable/bricolage-grotesque/files/bricolage-grotesque-latin-opsz-normal.woff2?url';
import { HeadContent, Outlet, Scripts, createRootRoute, useLocation } from '@tanstack/solid-router';
import bodyFont from '@fontsource-variable/figtree/files/figtree-latin-wght-normal.woff2?url';
/// <reference types="vite/client" />
import type { JSX } from '@solidjs/web';
import { Show } from 'solid-js';

import tokensCss from '~/ui/styles/tokens.css?url';
import fontsCss from '~/ui/styles/fonts.css?url';
import partsCss from '~/ui/styles/parts.css?url';
import siteCss from '~/site/site.css?url';
import { Footer } from '~/site/footer';
import { Header } from '~/site/header';
import { assets } from '~/site/data';
import { Toaster } from '~/ui/toast';

const preloadFont = (href: string) =>
	({ rel: 'preload', as: 'font', type: 'font/woff2', href, crossorigin: '' }) as const;

export const Route = createRootRoute({
	head: () => ({
		meta: [
			{ charset: 'utf-8' },
			{ name: 'viewport', content: 'width=device-width, initial-scale=1' },
			{ title: 'astral' },
		],
		links: [
			{ rel: 'icon', type: 'image/svg+xml', href: assets.logo },
			preloadFont(bodyFont),
			preloadFont(displayFont),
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
				<Scripts />
			</body>
		</html>
	);
}
