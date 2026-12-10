import { createFileRoute } from '@tanstack/solid-router';
import { onSettled } from 'solid-js';

export const Route = createFileRoute('/playground')({
	ssr: false,
	component: MovedToStudio,
});

function MovedToStudio() {
	onSettled(() => {
		window.location.replace(`/studio${window.location.search}${window.location.hash}`);
	});

	return null;
}
