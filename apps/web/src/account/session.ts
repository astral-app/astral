export const API = 'https://api.astral.llc';

const SESSION_KEY = 'astral.playground.session';
const SESSION_FRAGMENT = '#astral-session=';

/** The account session saved in this browser. */
export function readSession(): string | null {
	try {
		return localStorage.getItem(SESSION_KEY);
	} catch {
		return null;
	}
}

/** Saves or forgets the account session in this browser. */
export function writeSession(token: string | null) {
	try {
		if (token) {
			localStorage.setItem(SESSION_KEY, token);
		} else {
			localStorage.removeItem(SESSION_KEY);
		}
	} catch {
		return;
	}
}

/** Takes the session the sign-in redirect left in the URL fragment, and clears it from the address bar. */
export function takeFragmentSession(): string | null {
	if (!location.hash.startsWith(SESSION_FRAGMENT)) {
		return null;
	}

	const token = location.hash.slice(SESSION_FRAGMENT.length);

	history.replaceState(null, '', `${location.pathname}${location.search}`);

	return token || null;
}

/**
 * The service's Discord sign-in, which comes back to this page with a session.
 * @returns The URL to go to.
 */
export function signInUrl(): string {
	const target = `${location.origin}${location.pathname}${location.search}`;

	return `${API}/v1/account/web?return=${encodeURIComponent(target)}`;
}
