type WorkerEvent = Event & { waitUntil(promise: Promise<unknown>): void };
type WorkerFetch = WorkerEvent & {
	request: Request;
	respondWith(response: Promise<Response>): void;
};
type WorkerMessage = WorkerEvent & { data: { kind?: string; urls?: string[] } | null };
type OfflineScope = {
	addEventListener(type: 'install' | 'activate', listener: (event: WorkerEvent) => void): void;
	addEventListener(type: 'fetch', listener: (event: WorkerFetch) => void): void;
	addEventListener(type: 'message', listener: (event: WorkerMessage) => void): void;
	skipWaiting(): Promise<void>;
	clients: { claim(): Promise<void> };
	location: Location;
};

const worker = globalThis as unknown as OfflineScope;
const CACHE = 'astral-studio';
const PAGE = '/studio';
const FILE_LIST = '/studio-offline.json';
const HASHED = '/assets/';
const REVALIDATED = [
	'/studio/',
	'/screens/',
	'/discord-',
	'/studio-icon.svg',
	'/studio.webmanifest',
];
const PASSED = ['/api/', FILE_LIST, '/studio-service-worker.js'];
const PARALLEL_FETCHES = 16;

async function remember(cache: Cache, url: string) {
	if (await cache.match(url)) {
		return;
	}

	try {
		const response = await fetch(url);

		if (response.ok) {
			await cache.put(url, response);
		}
	} catch {
		return;
	}
}

async function rememberAll(urls: string[]) {
	const cache = await caches.open(CACHE);
	const queue = [...urls];
	const fetcher = async () => {
		for (let url = queue.shift(); url !== undefined; url = queue.shift()) {
			await remember(cache, url);
		}
	};

	await Promise.all(Array.from({ length: PARALLEL_FETCHES }, fetcher));
}

async function listedFiles(): Promise<string[]> {
	try {
		const response = await fetch(FILE_LIST);

		return response.ok ? ((await response.json()) as string[]) : [];
	} catch {
		return [];
	}
}

async function install() {
	const cache = await caches.open(CACHE);

	await cache.add(PAGE).catch(() => undefined);
	await rememberAll(await listedFiles());
	await worker.skipWaiting();
}

async function fromNetwork(request: Request, key: Request | string = request): Promise<Response> {
	const response = await fetch(request);

	if (response.ok && response.type === 'basic') {
		const copy = response.clone();

		void caches.open(CACHE).then((cache) => cache.put(key, copy));
	}

	return response;
}

async function networkFirst(request: Request, fallback?: string): Promise<Response> {
	try {
		return await fromNetwork(request);
	} catch (error) {
		const cached =
			(await caches.match(request)) ?? (fallback ? await caches.match(fallback) : undefined);

		if (cached) {
			return cached;
		}

		throw error;
	}
}

async function cacheFirst(request: Request): Promise<Response> {
	return (await caches.match(request)) ?? fromNetwork(request);
}

async function staleWhileRevalidate(request: Request, event: WorkerFetch): Promise<Response> {
	const cached = await caches.match(request);
	const fresh = fromNetwork(request);

	if (!cached) {
		return fresh;
	}

	event.waitUntil(fresh.catch(() => undefined));

	return cached;
}

function answer(event: WorkerFetch): Promise<Response> | undefined {
	const { request } = event;
	const url = new URL(request.url);

	if (
		request.method !== 'GET' ||
		request.headers.has('range') ||
		url.origin !== worker.location.origin ||
		PASSED.some((prefix) => url.pathname.startsWith(prefix))
	) {
		return undefined;
	}

	if (request.mode === 'navigate') {
		return url.pathname.startsWith(PAGE) ? networkFirst(request, PAGE) : undefined;
	}

	if (url.pathname.startsWith(HASHED)) {
		return cacheFirst(request);
	}

	if (REVALIDATED.some((prefix) => url.pathname.startsWith(prefix))) {
		return staleWhileRevalidate(request, event);
	}

	return networkFirst(request);
}

worker.addEventListener('install', (event) => event.waitUntil(install()));

worker.addEventListener('activate', (event) => event.waitUntil(worker.clients.claim()));

worker.addEventListener('fetch', (event) => {
	const response = answer(event);

	if (response) {
		event.respondWith(response);
	}
});

worker.addEventListener('message', (event) => {
	if (event.data?.kind === 'keep' && Array.isArray(event.data.urls)) {
		event.waitUntil(rememberAll(event.data.urls));
	}
});
