import { ApiError } from '~/server/api';

export const SYNC_KINDS = ['plugins', 'themes', 'icon-packs', 'font-packs', 'emoji-packs'] as const;
export const SYNC_CORE_BUCKET = 'astral';
export const SYNC_LOCAL_BUCKET_PREFIX = 'astral::';
/** Core settings that describe this device, never another one. */
export const SYNC_LOCAL_KEYS = new Set([
	'safe-mode',
	'developer-mode',
	'staff-devtools',
	'fps-overlay',
	'dev-pairing-code',
	'catalog',
	'catalog-refreshed-at',
	'update-notice',
	'restored',
	'reset',
	'enabledPlugin',
	'changelog-seen',
	'star-prompt-shown',
	'icon',
	'theme',
	'icon-pack',
	'emoji-pack',
	'font-pack',
	'crash-reports',
]);
export const SYNC_URL_MAX_LENGTH = 2048;
export const SYNC_MAX_INSTALLS = 500;
export const SYNC_SETTINGS_MAX_DEPTH = 8;
export const SYNC_MAX_STORE_BYTES = 64 * 1024;
export const SYNC_MAX_DOCUMENT_BYTES = 512 * 1024;
export const SYNC_MAX_STORES = 1000;
const STORE_NAME_MAX_LENGTH = 256;
const ID_PATTERN = /^[A-Za-z0-9_.-]{1,128}$/;

export type JsonValue = string | number | boolean | null | JsonValue[] | JsonObject;
export type JsonObject = { [key: string]: JsonValue };
export type SyncKind = (typeof SYNC_KINDS)[number];
export type SyncBucket = Record<string, JsonValue>;
export type SyncInstall = { id: string; url: string; enabled: boolean };
export type SyncKindDocument = { installs: SyncInstall[]; applied: string | null };
export type SyncDocument = {
	addons: Record<SyncKind, SyncKindDocument>;
	settings: Record<string, SyncBucket>;
};
/** The stored document. `revision` is `0` and `updatedAt` is `null` before the first save. */
export type SyncState = { revision: number; updatedAt: string | null; document: SyncDocument };

// Spelled out rather than looped over SYNC_KINDS so the compiler checks every kind is present.
function byKind<T>(make: (kind: SyncKind) => T): Record<SyncKind, T> {
	return {
		plugins: make('plugins'),
		themes: make('themes'),
		'icon-packs': make('icon-packs'),
		'font-packs': make('font-packs'),
		'emoji-packs': make('emoji-packs'),
	};
}

/**
 * The document a user has before their first save.
 * @returns No installs, nothing applied and no settings.
 */
export function emptySyncDocument(): SyncDocument {
	return { addons: byKind(() => ({ installs: [], applied: null })), settings: {} };
}

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function byteLength(value: JsonValue): number {
	return Buffer.byteLength(JSON.stringify(value));
}

/**
 * @description Normalises an install URL: http(s) only, credentials and fragment removed.
 * @param raw The URL as sent.
 * @returns The normalised URL, or `undefined` when it is not an acceptable install URL.
 */
export function normalizeInstallUrl(raw: string): string | undefined {
	if (!URL.canParse(raw)) return;

	const url = new URL(raw);

	if (url.protocol !== 'http:' && url.protocol !== 'https:') return;

	url.username = '';
	url.password = '';
	url.hash = '';

	return url.href.length <= SYNC_URL_MAX_LENGTH ? url.href : undefined;
}

function stripInstalls(kind: SyncKind, input: JsonValue | undefined): SyncInstall[] {
	const installs = new Map<string, SyncInstall>();
	const given = isObject(input) && Array.isArray(input.installs) ? input.installs : [];

	for (const install of given) {
		if (
			!isObject(install) ||
			typeof install.id !== 'string' ||
			typeof install.url !== 'string'
		) {
			continue;
		}

		const url = normalizeInstallUrl(install.url);

		if (!url || !ID_PATTERN.test(install.id)) {
			continue;
		}

		// Deleting first moves a duplicate to the end, so the last occurrence wins.
		installs.delete(install.id);
		installs.set(install.id, { id: install.id, url, enabled: install.enabled === true });
	}

	// Refused rather than cut, so the app reports it instead of losing the rest unseen.
	if (installs.size > SYNC_MAX_INSTALLS) {
		throw new ApiError(
			'sync_document_too_large',
			`Sync fits up to ${SYNC_MAX_INSTALLS} ${kind}. This device has ${installs.size}.`,
		);
	}

	return [...installs.values()];
}

// Plugins have nothing to apply; any other kind keeps its applied id only while it is installed.
function stripApplied(
	kind: SyncKind,
	input: JsonValue | undefined,
	installs: SyncInstall[],
): string | null {
	const applied = isObject(input) ? input.applied : null;

	if (kind === 'plugins' || typeof applied !== 'string') return null;

	return installs.some((install) => install.id === applied) ? applied : null;
}

function depth(value: JsonValue): number {
	if (typeof value !== 'object' || value === null) {
		return 0;
	}

	return 1 + Math.max(0, ...Object.values(value).map(depth));
}

function stripStore(name: string, store: JsonObject): SyncBucket | undefined {
	const stripped: SyncBucket = {};

	for (const [key, value] of Object.entries(store)) {
		if (name === SYNC_CORE_BUCKET && SYNC_LOCAL_KEYS.has(key)) {
			continue;
		}

		if (depth(value) > SYNC_SETTINGS_MAX_DEPTH) {
			continue;
		}

		stripped[key] = value;
	}

	if (!Object.keys(stripped).length || byteLength(stripped) > SYNC_MAX_STORE_BYTES) return;

	return stripped;
}

function isSyncedStore(name: string, installIds: Set<string>): boolean {
	// Manager stores are rebuilt from `addons`, so an addon named after one must not overwrite it.
	if (
		name.startsWith(SYNC_LOCAL_BUCKET_PREFIX) ||
		(SYNC_KINDS as readonly string[]).includes(name)
	) {
		return false;
	}

	return name === SYNC_CORE_BUCKET || installIds.has(name);
}

/**
 * @description Reduces an app's document to what Sync stores: install URLs, enabled and applied state,
 * and the settings of the core store and of synced addons. Anything else is dropped.
 * @param input The document as parsed from the request.
 * @returns The stripped document. Throws `sync_document_too_large` when it is still over a cap.
 */
export function stripSyncDocument(input: JsonValue | undefined): SyncDocument {
	const given = isObject(input) && isObject(input.addons) ? input.addons : {};
	const addons = byKind((kind) => {
		const installs = stripInstalls(kind, given[kind]);

		return { installs, applied: stripApplied(kind, given[kind], installs) };
	});

	const installIds = new Set(
		Object.values(addons).flatMap(({ installs }) => installs.map(({ id }) => id)),
	);
	const stores = isObject(input) && isObject(input.settings) ? input.settings : {};
	const settings: SyncDocument['settings'] = {};

	for (const name of Object.keys(stores).sort().slice(0, SYNC_MAX_STORES)) {
		const store = stores[name];

		if (
			name.length > STORE_NAME_MAX_LENGTH ||
			!isObject(store) ||
			!isSyncedStore(name, installIds)
		) {
			continue;
		}

		const stripped = stripStore(name, store);

		if (stripped) {
			settings[name] = stripped;
		}
	}

	const document = { addons, settings };

	if (byteLength(document) > SYNC_MAX_DOCUMENT_BYTES) {
		throw new ApiError('sync_document_too_large', 'The Sync document is too large.');
	}

	return document;
}
