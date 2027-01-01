import type { KeptAnswer } from '~/studio/engine/rust/phone-har.gen';

const STORAGE_KEY = 'astral.studio.kept-answers';
const MOST_ADDONS = 20;

type Stored = [plugin: string, answers: KeptAnswer[]][];

function readStored(): Stored {
	try {
		return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]') as Stored;
	} catch {
		return [];
	}
}

/**
 * Finds the answers the author wrote for an addon's requests.
 * @param plugin The addon's id.
 * @returns The answers.
 */
export function answersFor(plugin: string): KeptAnswer[] {
	return readStored().find(([id]) => id === plugin)?.[1] ?? [];
}

/**
 * Keeps the answers written for an addon, in place of those before.
 * @param plugin The addon's id.
 * @param answers The answers.
 */
export function keepAnswers(plugin: string, answers: KeptAnswer[]) {
	const others = readStored().filter(([id]) => id !== plugin);
	const stored: Stored = answers.length > 0 ? [[plugin, answers], ...others] : others;

	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(stored.slice(0, MOST_ADDONS)));
	} catch {
		return;
	}
}

/**
 * Whether two requests get the same answer.
 * @param one A request or answer.
 * @param other Another.
 * @returns True for the same method and address.
 */
export function isSameRequest(
	one: Pick<KeptAnswer, 'method' | 'url'>,
	other: Pick<KeptAnswer, 'method' | 'url'>,
): boolean {
	return one.method === other.method && one.url === other.url;
}
