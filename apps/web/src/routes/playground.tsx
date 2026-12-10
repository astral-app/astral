import { ClientOnly, createFileRoute } from '@tanstack/solid-router';
import { Loading, Show, lazy } from 'solid-js';

import { DesktopNotice, createNarrowWindow } from '~/playground/desktop-notice';

// The playground runs Pluto in wasm and reads the URL hash, so it loads in the browser only.
const PlaygroundApp = lazy(() =>
	import('~/playground/app').then((module) => ({ default: module.PlaygroundApp })),
);

export const Route = createFileRoute('/playground')({
	ssr: false,
	head: () => ({
		meta: [
			{ title: 'astral ~ playground' },
			{
				name: 'description',
				content:
					'Build astral plugins, themes, icon packs and font packs against a simulated Discord, in your browser.',
			},
		],
	}),
	component: PlaygroundPage,
});

function PlaygroundPage() {
	const narrow = createNarrowWindow();
	const fallback = <p class='pg-loading'>Loading…</p>;

	return (
		<ClientOnly fallback={fallback}>
			<Show when={!narrow()} fallback={<DesktopNotice />}>
				<Loading fallback={fallback}>
					<PlaygroundApp />
				</Loading>
			</Show>
		</ClientOnly>
	);
}
