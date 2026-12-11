import { createSignal, onSettled } from 'solid-js';

/** Phones, at the same width the site's CSS treats as narrow. */
export const PHONE_QUERY = '(max-width: 640px)';

/**
 * Follows a media query. False on the server and until the page runs, so prerendered HTML is the wide layout.
 * @param query The media query.
 * @returns Whether it matches now.
 */
export function createMediaQuery(query: string) {
	const [matches, setMatches] = createSignal(false);

	onSettled(() => {
		const list = matchMedia(query);
		const update = () => setMatches(list.matches);

		update();
		list.addEventListener('change', update);

		return () => list.removeEventListener('change', update);
	});

	return matches;
}
