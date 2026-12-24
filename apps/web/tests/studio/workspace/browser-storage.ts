import { mock } from 'bun:test';

function pretend(globals: object) {
	for (const [name, value] of Object.entries(globals)) {
		Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
	}
}

/**
 * Gives the studio an empty localStorage, which the studios of one test share like tabs of one browser.
 * @returns What is stored, by key.
 */
export function browserStorage(): Map<string, string> {
	const stored = new Map<string, string>();

	pretend({
		localStorage: {
			getItem: (key: string) => stored.get(key) ?? null,
			setItem: (key: string, text: string) => stored.set(key, text),
			removeItem: (key: string) => stored.delete(key),
		},
		location: new URL('https://astral.test/studio'),
		addEventListener: () => undefined,
	});

	return stored;
}

/** Another computer's copy of the account, answering a sync only when told to. */
export class Account {
	private answers: (() => void)[] = [];

	constructor(private readonly merge: (sent: object) => object) {
		pretend({
			fetch: mock(async (_url: string, { method, body }: RequestInit) => {
				if (method !== 'PUT') {
					return Response.json({ user: { id: '1', name: 'Ada', image: null } });
				}

				const sent = JSON.parse(String(body)) as object;

				await new Promise<void>((resolve) => this.answers.push(resolve));

				return Response.json(this.merge(sent));
			}),
		});
	}

	/** Lets the answer to the oldest sync through and waits until the studio took it. */
	async answer() {
		while (this.answers.length === 0) {
			await Bun.sleep(1);
		}

		this.answers.shift()?.();
		await Bun.sleep(5);
	}
}
