const WORKER_URL = '/studio-service-worker.js';
const SCOPE = '/';
const DEVELOPMENT_SWITCH = 'offline';

function loadedFiles(): string[] {
	return performance
		.getEntriesByType('resource')
		.map(({ name }) => new URL(name))
		.filter((url) => url.origin === location.origin && !url.pathname.startsWith('/api/'))
		.map((url) => url.pathname + url.search);
}

/**
 * Installs the studio's service worker, so it opens and runs without a network after one visit.
 * @returns Whether it registered.
 */
export async function keepStudioOffline(): Promise<boolean> {
	const wanted =
		!import.meta.env.DEV || new URLSearchParams(location.search).has(DEVELOPMENT_SWITCH);

	if (!wanted || !('serviceWorker' in navigator)) {
		return false;
	}

	try {
		await navigator.serviceWorker.register(WORKER_URL, { scope: SCOPE });

		const ready = await navigator.serviceWorker.ready;

		ready.active?.postMessage({ kind: 'keep', urls: loadedFiles() });

		return true;
	} catch (error) {
		console.warn('Failed to register the studio service worker:', error);

		return false;
	}
}
