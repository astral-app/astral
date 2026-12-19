import { ClientOnly, createFileRoute } from '@tanstack/solid-router';
import { Loading, lazy } from 'solid-js';

import { linkPreview } from '~/site/link-preview';

const STUDIO_DESCRIPTION =
	'Build astral plugins, themes, icon packs and font packs against a simulated Discord, in your browser.';

// addon studio runs Pluto in wasm and reads the URL hash, so it loads in the browser only.
const StudioApp = lazy(() =>
	import('~/studio/app').then((module) => ({ default: module.StudioApp })),
);

export const Route = createFileRoute('/studio')({
	ssr: false,
	head: () => ({
		meta: [
			{ title: 'astral ~ addon studio' },
			{ name: 'description', content: STUDIO_DESCRIPTION },
			...linkPreview('studio.png', 'astral addon studio', STUDIO_DESCRIPTION),
		],
		links: [{ rel: 'manifest', href: '/studio.webmanifest' }],
	}),
	component: StudioPage,
});

function StudioPage() {
	const fallback = <p class='pg-loading'>Loading…</p>;

	return (
		<ClientOnly fallback={fallback}>
			<Loading fallback={fallback}>
				<StudioApp />
			</Loading>
		</ClientOnly>
	);
}
