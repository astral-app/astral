import type { CloudState, Collections } from "./collections.svelte.ts";

const API = "https://api.astral.llc";
const SESSION_KEY = "astral.playground.session";
const SESSION_FRAGMENT = "#astral-session=";
const SYNC_DELAY_MS = 2000;

export type CloudAccount = { id: string; name: string; image: string | null };
export type CloudStatus = { kind: "idle" } | { kind: "syncing" } | { kind: "synced"; at: number } | { kind: "failed"; message: string };

type ApiError = { code?: string; message?: string };

function readSession(): string | null {
	try {
		return localStorage.getItem(SESSION_KEY);
	} catch {
		return null;
	}
}

function writeSession(token: string | null) {
	try {
		if (token) localStorage.setItem(SESSION_KEY, token);
		else localStorage.removeItem(SESSION_KEY);
	} catch {
		return;
	}
}

function takeFragmentSession(): string | null {
	if (!location.hash.startsWith(SESSION_FRAGMENT)) return null;
	const token = location.hash.slice(SESSION_FRAGMENT.length);
	history.replaceState(null, "", `${location.pathname}${location.search}`);
	return token || null;
}

function isCloudState(value: unknown): value is CloudState {
	return typeof value === "object" && value !== null && Array.isArray((value as CloudState).collections);
}

export class Cloud {
	account = $state<CloudAccount | null>(null);
	status = $state<CloudStatus>({ kind: "idle" });
	private token = $state<string | null>(null);
	private pending?: ReturnType<typeof setTimeout>;
	private syncedChanges = -1;

	constructor(private collections: Collections) {}

	get signedIn(): boolean {
		return this.account !== null;
	}

	private async request<T>(method: string, path: string, body?: unknown): Promise<T> {
		const response = await fetch(`${API}${path}`, {
			method,
			headers: { authorization: `Bearer ${this.token}`, ...(body === undefined ? {} : { "content-type": "application/json" }) },
			body: body === undefined ? undefined : JSON.stringify(body),
		});
		if (response.status === 401) {
			this.forget();
			throw new Error("Your session ended. Sign in again.");
		}
		const parsed: unknown = await response.json().catch(() => ({}));
		if (!response.ok) throw new Error((parsed as ApiError).message ?? `astral answered ${response.status}.`);
		return parsed as T;
	}

	async start() {
		const fresh = takeFragmentSession();
		if (fresh) writeSession(fresh);
		this.token = readSession();
		if (!this.token) return;
		try {
			const me = await this.request<{ user: CloudAccount }>("GET", "/v1/account/me");
			this.account = { id: me.user.id, name: me.user.name, image: me.user.image };
			await this.sync();
		} catch (failure) {
			this.status = { kind: "failed", message: failure instanceof Error ? failure.message : String(failure) };
		}
		addEventListener("focus", () => void this.sync());
	}

	signInUrl(): string {
		const target = `${location.origin}${location.pathname}${location.search}`;
		return `${API}/v1/account/web?return=${encodeURIComponent(target)}`;
	}

	private forget() {
		this.token = null;
		this.account = null;
		this.status = { kind: "idle" };
		writeSession(null);
	}

	async signOut() {
		if (this.token) await this.request("DELETE", "/v1/account/session").catch(() => {});
		this.forget();
	}

	async deleteOnline() {
		await this.request("DELETE", "/v1/playground/workspace");
		this.status = { kind: "idle" };
	}

	schedule() {
		if (!this.signedIn || this.collections.changes === this.syncedChanges) return;
		clearTimeout(this.pending);
		this.pending = setTimeout(() => void this.sync(), SYNC_DELAY_MS);
	}

	async sync() {
		if (!this.signedIn || this.status.kind === "syncing") return;
		clearTimeout(this.pending);
		const changes = this.collections.changes;
		this.status = { kind: "syncing" };
		try {
			const merged = await this.request<unknown>("PUT", "/v1/playground/workspace", this.collections.cloudState());
			if (!isCloudState(merged)) throw new Error("astral sent back something that isn't a workspace.");
			this.collections.adopt({ collections: merged.collections, deleted: merged.deleted ?? {} });
			this.syncedChanges = changes;
			this.status = { kind: "synced", at: Date.now() };
		} catch (failure) {
			this.status = { kind: "failed", message: failure instanceof Error ? failure.message : String(failure) };
		}
		if (this.collections.changes !== changes) this.schedule();
	}
}
