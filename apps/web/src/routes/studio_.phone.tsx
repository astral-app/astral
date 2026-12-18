import { ClientOnly, createFileRoute } from '@tanstack/solid-router';
import { Loading, lazy } from 'solid-js';

const PhoneApp = lazy(() =>
	import('~/studio/phone-app').then((module) => ({ default: module.PhoneApp })),
);

export const Route = createFileRoute('/studio_/phone')({
	ssr: false,
	head: () => ({ meta: [{ title: 'astral ~ phone' }] }),
	component: PhonePage,
});

function PhonePage() {
	const fallback = <p class='pg-loading'>Loading…</p>;

	return (
		<ClientOnly fallback={fallback}>
			<Loading fallback={fallback}>
				<PhoneApp />
			</Loading>
		</ClientOnly>
	);
}
