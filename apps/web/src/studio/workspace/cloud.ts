import { createSignal, flush } from 'solid-js';

import { API, readSession, signInUrl, takeFragmentSession, writeSession } from '~/account/session';
import type { Caller, Me } from '~/studio/engine/rust/service-account.gen';
import type { Failure } from '~/studio/engine/rust/service-api.gen';
import type { Profile } from '~/studio/engine/rust/service-mirror.gen';
import type { State } from '~/studio/engine/rust/studio-projects-merge.gen';
import type { CloudState, Projects } from './projects';

const SYNC_DELAY_MS = 2000;
const FIRST_RETRY_MS = 5000;
const LONGEST_RETRY_MS = 300_000;
const TOO_MANY_REQUESTS = 429;
const SERVER_ERROR = 500;

export type CloudAccount = Omit<Caller, 'role'>;
export type CloudStatus =
	| { kind: 'idle' }
	| { kind: 'syncing' }
	| { kind: 'synced'; at: number; note?: string }
	| { kind: 'failed'; message: string; retryAt?: number };

/** How the signed-in account looks in Discord. */
export type CloudProfile = Pick<
	Profile,
	'name' | 'username' | 'avatar' | 'color' | 'decoration' | 'nameplate' | 'tag'
>;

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

/** An answer that refused the request, with its status. */
class Refused extends Error {
	constructor(
		readonly status: number,
		message: string,
	) {
		super(message);
	}
}

/** Whether the same request could work later: no connection, too many requests, or a problem of the service. */
// UNKNOWN: a catch clause can receive any value.
function mayPass(failure: unknown): boolean {
	return failure instanceof Refused
		? failure.status === TOO_MANY_REQUESTS || failure.status >= SERVER_ERROR
		: failure instanceof TypeError;
}

export class Cloud {
	private readonly accountSignal = createSignal<CloudAccount | null>(null);
	private readonly profileSignal = createSignal<CloudProfile | null>(null);
	private readonly statusSignal = createSignal<CloudStatus>({ kind: 'idle' });
	private token: string | null = null;
	private pending?: ReturnType<typeof setTimeout>;
	private syncedChanges = -1;
	private retryDelay = FIRST_RETRY_MS;

	constructor(
		private projects: Projects,
		private adopt: (state: CloudState) => Promise<void>,
		private storeFiles: () => Promise<string | undefined>,
	) {}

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

	/** @returns True while this browser holds a session, even before the service confirmed it. */
	get hasSession(): boolean {
		return this.token !== null;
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

	/**
	 * Calls the service with the session; a 401 signs out.
	 * @param method The method.
	 * @param path The path under the service's address.
	 * @param body JSON as text, or the bytes of a file.
	 * @returns The answer, whatever its status.
	 */
	async send(
		method: string,
		path: string,
		body?: string | Uint8Array<ArrayBuffer>,
	): Promise<Response> {
		const headers: Record<string, string> = { authorization: `Bearer ${this.token}` };

		if (body !== undefined) {
			headers['content-type'] =
				typeof body === 'string' ? 'application/json' : 'application/octet-stream';
		}

		const response = await fetch(`${API}${path}`, { method, headers, body });

		if (response.status === 401) {
			this.forget();
			throw new Refused(response.status, 'Your session ended. Sign in again.');
		}

		return response;
	}

	private async request<T>(method: string, path: string, body?: CloudState): Promise<T> {
		const response = await this.send(
			method,
			path,
			body === undefined ? undefined : JSON.stringify(body),
		);
		const parsed = (await response.json().catch(() => ({}))) as T & Partial<Failure>;

		if (!response.ok) {
			throw new Refused(
				response.status,
				parsed.message ?? `astral answered ${response.status}.`,
			);
		}

		return parsed;
	}

	/** Picks up a session from the sign-in redirect or storage, then syncs, and again on every focus and once back online. */
	async start() {
		const fresh = takeFragmentSession();

		if (fresh) {
			writeSession(fresh);
		}

		this.token = readSession();

		if (!this.token) {
			return;
		}

		await this.sync();
		addEventListener('focus', () => void this.sync());
		addEventListener('online', () => void this.sync());
	}

	/** Asks the service who is signed in, once. */
	private async identify() {
		if (this.signedIn) {
			return;
		}

		const me = await this.request<Me>('GET', '/v1/account/me');

		this.account = { id: me.user.id, name: me.user.name, image: me.user.image };
		void this.loadProfile(this.account);
	}

	/**
	 * Notes a failed sync, and tries again after a pause that grows each time.
	 * @returns Whether it will try again.
	 */
	// UNKNOWN: a catch clause can receive any value.
	private failed(failure: unknown): boolean {
		const message = messageOf(failure);

		if (!this.hasSession || !mayPass(failure)) {
			this.status = { kind: 'failed', message };
			return false;
		}

		const delay = this.retryDelay;

		this.retryDelay = Math.min(delay * 2, LONGEST_RETRY_MS);
		this.status = { kind: 'failed', message, retryAt: Date.now() + delay };
		clearTimeout(this.pending);
		this.pending = setTimeout(() => void this.sync(), delay);

		return true;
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
		const profile = await this.request<Profile>('GET', '/v1/studio/profile').catch(() => plain);

		if (this.signedIn) {
			this.profile = profile;
		}
	}

	/**
	 * The service's Discord sign-in, which comes back to this page with a session.
	 * @returns The URL to go to.
	 */
	signInUrl(): string {
		return signInUrl();
	}

	/** Drops the session here without telling the service. */
	private forget() {
		clearTimeout(this.pending);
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

	async deleteOnline() {
		await this.request('DELETE', '/v1/playground/workspace');
		this.status = { kind: 'idle' };
	}

	/** Syncs a moment after the last change, so a burst of edits sends once. */
	schedule() {
		if (!this.hasSession || this.projects.changes === this.syncedChanges) {
			return;
		}

		clearTimeout(this.pending);
		this.pending = setTimeout(() => void this.sync(), SYNC_DELAY_MS);
	}

	async sync() {
		if (!this.hasSession || this.status.kind === 'syncing') {
			return;
		}

		clearTimeout(this.pending);
		this.status = { kind: 'syncing' };

		let changes = this.projects.changes;

		try {
			await this.identify();

			const note = await this.storeFiles();

			changes = this.projects.changes;

			const merged = await this.request<State>(
				'PUT',
				'/v1/playground/workspace',
				this.projects.cloudState(),
			);

			if (!isCloudState(merged)) {
				throw new Error("astral sent back something that isn't a workspace.");
			}

			await this.adopt({
				collections: merged.collections,
				deleted: merged.deleted ?? {},
			});
			this.syncedChanges = changes;
			this.retryDelay = FIRST_RETRY_MS;
			this.status = { kind: 'synced', at: Date.now(), note };
		} catch (failure) {
			if (this.failed(failure)) {
				return;
			}
		}

		if (this.projects.changes !== changes) {
			this.schedule();
		}
	}
}
