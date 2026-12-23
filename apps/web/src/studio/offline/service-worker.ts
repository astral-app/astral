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
	clients: { claim(): Promise<void> };
	location: Location;
};

const worker = globalThis as unknown as OfflineScope;
const CACHE = 'astral-studio';
const PAGE = '/studio';
const FILE_LIST = '/studio-offline.json';
const BUILD_LIST = `${FILE_LIST}?build=${import.meta.env.STUDIO_BUILD}`;
const HASHED = '/assets/';
const REPLACED_EACH_BUILD = [
	HASHED,
	'/screens/',
	'/studio/preview.wasm',
	'/studio/discord-icons.pack',
	FILE_LIST,
];
const REVALIDATED = ['/screens/', '/discord-', '/studio-icon.svg', '/studio.webmanifest'];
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

async function listedFiles(cache: Cache): Promise<string[]> {
	await remember(cache, BUILD_LIST);

	const list = await cache.match(BUILD_LIST);

	return list ? ((await list.json()) as string[]) : [];
}

async function install() {
	const cache = await caches.open(CACHE);

	await cache.add(PAGE).catch(() => undefined);
	await rememberAll(await listedFiles(cache));
}

async function dropOldBuilds() {
	const cache = await caches.open(CACHE);
	const listed = await listedFiles(cache);

	if (listed.length === 0) {
		return;
	}

	const current = new Set([BUILD_LIST, ...listed]);
	const outdated = (await cache.keys()).filter(({ url }) => {
		const { pathname, search } = new URL(url);

		return (
			REPLACED_EACH_BUILD.some((prefix) => pathname.startsWith(prefix)) &&
			!current.has(pathname + search)
		);
	});

	await Promise.all(outdated.map((request) => cache.delete(request)));
}

async function activate() {
	await dropOldBuilds();
	await worker.clients.claim();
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

worker.addEventListener('activate', (event) => event.waitUntil(activate()));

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
