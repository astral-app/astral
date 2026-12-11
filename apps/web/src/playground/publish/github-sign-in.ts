const SERVICE = 'https://api.astral.llc';
const TOKEN_KEY = 'astral.studio.github-token';
const TOKEN_FRAGMENT = /^#github-token=([\w-]+)$/;

/**
 * Keeps a GitHub token the publishing sign-in handed back in the URL, and clears it from the address bar.
 * @returns True when a token arrived with this page load.
 */
export function takeReturnedToken(): boolean {
	const match = TOKEN_FRAGMENT.exec(location.hash);

	if (!match?.[1]) {
		return false;
	}

	sessionStorage.setItem(TOKEN_KEY, match[1]);
	history.replaceState(history.state, '', location.pathname + location.search);

	return true;
}

/**
 * The GitHub token for this tab, if the user signed in to publish.
 * @returns The token, or undefined before sign-in.
 */
export function githubToken(): string | undefined {
	return sessionStorage.getItem(TOKEN_KEY) ?? undefined;
}

/** Forgets the token, after GitHub refused it. */
export function forgetGithubToken() {
	sessionStorage.removeItem(TOKEN_KEY);
}

/** Leaves for GitHub's sign-in through astral's service, which sends the user back here with a token. */
export function signInToGithub() {
	const back = `${location.origin}${location.pathname}`;

	location.assign(`${SERVICE}/github/publish?return=${encodeURIComponent(back)}`);
}
