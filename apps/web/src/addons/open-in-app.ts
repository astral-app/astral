import { inForm, linkForm } from './astral-link';

/** Ends the address of a card's Open in astral button. astral opens it by itself; `CARD_QUERY` in links.rs is the same. */
export const OPEN_QUERY = '?open=astral';

/**
 * Sends a phone that came from a card's Open in astral button on to the app, when astral there didn't catch the link.
 * @param id The addon's id.
 */
export function openInApp(id: string) {
	const isPhone = matchMedia('(pointer: coarse)').matches;

	if (location.search !== OPEN_QUERY || !isPhone) return;

	history.replaceState(history.state, '', location.pathname);
	location.assign(
		inForm(
			`astral://addon/${id}`,
			linkForm() === 'livecontainer' ? 'livecontainer' : 'discord',
		),
	);
}
