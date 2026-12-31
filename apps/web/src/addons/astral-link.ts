import { createSignal } from 'solid-js';

/** Which app opens an astral link: iOS itself, a jailbroken phone's own Discord, or LiveContainer. */
export type LinkForm = 'astral' | 'discord' | 'livecontainer';

const LINK_FORM = 'astral.link-form';
const ASTRAL_FORM = 'astral://';
const DISCORD_FORM = 'discord://app/astral/';
const LIVE_CONTAINER_FORM = 'livecontainer://open-url?url=';

const [linkForm, setLinkForm] = createSignal<LinkForm>('astral');

export { linkForm };

/** Reads the choice a visit made before. Call it in the browser, never while prerendering. */
export function restoreLinkForm() {
	const stored = localStorage.getItem(LINK_FORM);

	setLinkForm(stored === 'discord' || stored === 'livecontainer' ? stored : 'astral');
}

/**
 * Chooses which app opens astral links, for this visit and the next ones.
 * @param form The app.
 */
export function chooseLinkForm(form: LinkForm) {
	if (form === 'astral') {
		localStorage.removeItem(LINK_FORM);
	} else {
		localStorage.setItem(LINK_FORM, form);
	}

	setLinkForm(form);
}

/**
 * The same astral link in the form one app understands.
 * @param link An astral:// link.
 * @param form The app that should open it.
 * @returns The link. LiveContainer takes the whole address in Base64.
 */
export function inForm(link: string, form: LinkForm): string {
	if (form === 'livecontainer') {
		return `${LIVE_CONTAINER_FORM}${btoa(link)}`;
	}

	return form === 'discord' ? link.replace(ASTRAL_FORM, DISCORD_FORM) : link;
}
