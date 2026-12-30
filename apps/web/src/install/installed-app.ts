type RelatedApp = { platform: string; id?: string; version?: string };
export type RelatedApps = { getInstalledRelatedApps?: () => Promise<RelatedApp[]> };

const PATCHED_APP = 'com.discord';

/**
 * Asks the browser whether the patched app is on this phone. Only Chromium on Android answers, and only for an app that names this site as its own.
 * @param browser The browser to ask.
 * @returns The version of Discord inside the app, empty when unnamed, or `undefined` when the app isn't known to be here.
 */
export async function installedDiscord(browser: RelatedApps): Promise<string | undefined> {
	try {
		const apps = await browser.getInstalledRelatedApps?.();
		const app = apps?.find((candidate) => candidate.id === PATCHED_APP);

		const [version = ''] = app?.version?.split(' ') ?? [];

		return app && version;
	} catch {
		return undefined;
	}
}
