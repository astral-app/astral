import { cell } from '~/studio/cell';

const WORKER_URL = '/studio-service-worker.js';
const SCOPE = '/';
const DEVELOPMENT_SWITCH = 'offline';
const CACHE = 'astral-studio';
const EVERYTHING = '/studio-offline/everything';

/** How much of the studio works without a network: nothing, what has been opened, or all of it. */
export type OfflineCopy = 'none' | 'opened' | 'downloading' | 'everything';

/** The copy of the studio this browser keeps. */
export const offlineCopy = cell<OfflineCopy>('none');

function loadedFiles(): string[] {
	return performance
		.getEntriesByType('resource')
		.map(({ name }) => new URL(name))
		.filter((url) => url.origin === location.origin && !url.pathname.startsWith('/api/'))
		.map((url) => url.pathname + url.search);
}

async function keepsEverything(): Promise<boolean> {
	const cache = await caches.open(CACHE);

	return (await cache.match(EVERYTHING)) !== undefined;
}

/**
 * Installs the studio's service worker, so what was opened once opens and runs without a network.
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
		offlineCopy.set((await keepsEverything()) ? 'everything' : 'opened');

		return true;
	} catch (error) {
		console.warn('Failed to register the studio service worker:', error);

		return false;
	}
}

/**
 * Downloads every screen, language, sound and picture of the studio, for this build and each later one.
 * @returns Whether all of them are kept.
 */
export async function keepEverythingOffline(): Promise<boolean> {
	const registration = await navigator.serviceWorker.ready;
	const newest = registration.installing ?? registration.waiting ?? registration.active;

	if (!newest) {
		return false;
	}

	offlineCopy.set('downloading');

	const { port1: answer, port2: port } = new MessageChannel();
	const kept = await new Promise<boolean>((resolve) => {
		answer.addEventListener('message', ({ data }) => resolve(data === true), { once: true });
		answer.start();
		newest.postMessage({ kind: 'keep-everything' }, [port]);
	});

	answer.close();
	offlineCopy.set(kept ? 'everything' : 'opened');

	return kept;
}
