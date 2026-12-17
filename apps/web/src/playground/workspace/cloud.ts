import { createSignal, flush } from 'solid-js';

import type { CloudState, Collections } from './collections';

const API = 'https://api.astral.llc';
const SESSION_KEY = 'astral.playground.session';
const SESSION_FRAGMENT = '#astral-session=';
const SYNC_DELAY_MS = 2000;

export type CloudAccount = { id: string; name: string; image: string | null };
export type CloudStatus =
	| { kind: 'idle' }
	| { kind: 'syncing' }
	| { kind: 'synced'; at: number }
	| { kind: 'failed'; message: string };

type ApiError = { code?: string; message?: string };
type Me = { user: CloudAccount };

/** How the signed-in account looks in Discord. */
export type CloudProfile = {
	name: string;
	username: string;
	avatar: string | null;
	color: string | null;
	decoration: string | null;
	nameplate: string | null;
	tag: { name: string; badge: string | null } | null;
};

/** The account session saved in this browser. */
function readSession(): string | null {
	try {
		return localStorage.getItem(SESSION_KEY);
	} catch {
		return null;
	}
}

/** Saves or forgets the account session in this browser. */
function writeSession(token: string | null) {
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
function takeFragmentSession(): string | null {
	if (!location.hash.startsWith(SESSION_FRAGMENT)) {
		return null;
	}

	const token = location.hash.slice(SESSION_FRAGMENT.length);

	history.replaceState(null, '', `${location.pathname}${location.search}`);

	return token || null;
}

/** True for a workspace the service sent back. */
function isCloudState(value: unknown): value is CloudState {
	return (
		typeof value === 'object' &&
		value !== null &&
		Array.isArray((value as Partial<CloudState>).collections)
	);
}

/** The error message of anything thrown. */
// UNKNOWN: a catch clause can receive any value.
function messageOf(failure: unknown): string {
	return failure instanceof Error ? failure.message : String(failure);
}

/** Syncs the collections with the signed-in astral account through `apps/service`. */
export class Cloud {
	private readonly accountSignal = createSignal<CloudAccount | null>(null);
	private readonly profileSignal = createSignal<CloudProfile | null>(null);
	private readonly statusSignal = createSignal<CloudStatus>({ kind: 'idle' });
	private token: string | null = null;
	private pending?: ReturnType<typeof setTimeout>;
	private syncedChanges = -1;

	constructor(private collections: Collections) {}

	/** @returns The signed-in account. */
	get account(): CloudAccount | null {
		return this.accountSignal[0]();
	}

	set account(value: CloudAccount | null) {
		this.accountSignal[1](value);
		flush();
	}

	/** @returns The signed-in account's Discord profile. */
	get profile(): CloudProfile | null {
		return this.profileSignal[0]();
	}

	set profile(value: CloudProfile | null) {
		this.profileSignal[1](value);
		flush();
	}

	/** @returns The session the service knows this browser by, while signed in. */
	get session(): string | null {
		return this.signedIn ? this.token : null;
	}

	/** @returns Where the last sync got to. */
	get status(): CloudStatus {
		return this.statusSignal[0]();
	}

	set status(value: CloudStatus) {
		this.statusSignal[1](value);
		flush();
	}

	/** @returns True while an account is signed in. */
	get signedIn(): boolean {
		return this.account !== null;
	}

	/** Calls the service with the session; a 401 signs out. */
	private async request<T>(method: string, path: string, body?: CloudState): Promise<T> {
		const headers: Record<string, string> = { authorization: `Bearer ${this.token}` };

		if (body !== undefined) {
			headers['content-type'] = 'application/json';
		}

		const response = await fetch(`${API}${path}`, {
			method,
			headers,
			body: body === undefined ? undefined : JSON.stringify(body),
		});

		if (response.status === 401) {
			this.forget();
			throw new Error('Your session ended. Sign in again.');
		}

		const parsed = (await response.json().catch(() => ({}))) as T & ApiError;

		if (!response.ok) {
			throw new Error(parsed.message ?? `astral answered ${response.status}.`);
		}

		return parsed;
	}

	/** Picks up a session from the sign-in redirect or storage, then syncs, and again on every focus. */
	async start() {
		const fresh = takeFragmentSession();

		if (fresh) {
			writeSession(fresh);
		}

		this.token = readSession();

		if (!this.token) {
			return;
		}

		try {
			const me = await this.request<Me>('GET', '/v1/account/me');

			this.account = { id: me.user.id, name: me.user.name, image: me.user.image };
			void this.loadProfile(this.account);
			await this.sync();
		} catch (failure) {
			this.status = { kind: 'failed', message: messageOf(failure) };
		}

		addEventListener('focus', () => void this.sync());
	}

	/** Reads how the account looks in Discord, and falls back to its name and picture. */
	private async loadProfile(account: CloudAccount) {
		const plain: CloudProfile = {
			name: account.name,
			username: '',
			avatar: account.image,
			color: null,
			decoration: null,
			nameplate: null,
			tag: null,
		};
		const profile = await this.request<CloudProfile>('GET', '/v1/studio/profile').catch(
			() => plain,
		);

		if (this.signedIn) {
			this.profile = profile;
		}
	}

	/**
	 * The service's Discord sign-in, which comes back to this page with a session.
	 * @returns The URL to go to.
	 */
	signInUrl(): string {
		const target = `${location.origin}${location.pathname}${location.search}`;

		return `${API}/v1/account/web?return=${encodeURIComponent(target)}`;
	}

	/** Drops the session here without telling the service. */
	private forget() {
		this.token = null;
		this.account = null;
		this.profile = null;
		this.status = { kind: 'idle' };
		writeSession(null);
	}

	/** Ends the session on the service, then here. */
	async signOut() {
		if (this.token) {
			await this.request('DELETE', '/v1/account/session').catch(() => undefined);
		}

		this.forget();
	}

	/** Deletes the collections saved to the account. The ones in this browser stay. */
	async deleteOnline() {
		await this.request('DELETE', '/v1/playground/workspace');
		this.status = { kind: 'idle' };
	}

	/** Syncs a moment after the last change, so a burst of edits sends once. */
	schedule() {
		if (!this.signedIn || this.collections.changes === this.syncedChanges) {
			return;
		}

		clearTimeout(this.pending);
		this.pending = setTimeout(() => void this.sync(), SYNC_DELAY_MS);
	}

	/** Sends the collections, takes the merged result back, and goes again if they changed meanwhile. */
	async sync() {
		if (!this.signedIn || this.status.kind === 'syncing') {
			return;
		}

		clearTimeout(this.pending);
		const changes = this.collections.changes;

		this.status = { kind: 'syncing' };

		try {
			const merged = await this.request<CloudState>(
				'PUT',
				'/v1/playground/workspace',
				this.collections.cloudState(),
			);

			if (!isCloudState(merged)) {
				throw new Error("astral sent back something that isn't a workspace.");
			}

			this.collections.adopt({
				collections: merged.collections,
				deleted: merged.deleted ?? {},
			});
			this.syncedChanges = changes;
			this.status = { kind: 'synced', at: Date.now() };
		} catch (failure) {
			this.status = { kind: 'failed', message: messageOf(failure) };
		}

		if (this.collections.changes !== changes) {
			this.schedule();
		}
	}
}
