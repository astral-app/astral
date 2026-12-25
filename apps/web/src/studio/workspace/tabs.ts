import type { StoredChange } from './stored-change';

const CHANNEL = 'astral.studio.tabs';

/** What another tab changed in a studio file; a file written whole is only named, as it can be large. */
export type TabNews = { from: string; key: string; change?: StoredChange };

/** Tells this tab's own changes from another's. */
export const TAB = crypto.randomUUID();

let channel: BroadcastChannel | undefined;

/**
 * Tells the browser's other tabs about a change once it is saved.
 * @param news The change.
 */
export function tellTabs({ change, ...news }: TabNews) {
	channel ??= new BroadcastChannel(CHANNEL);
	channel.postMessage(change?.kind === 'whole' ? news : { ...news, change });
}

/**
 * Listens for what other tabs save.
 * @param heard Called with each change.
 * @returns Stops listening.
 */
export function onTabNews(heard: (news: TabNews) => void): () => void {
	const news = new BroadcastChannel(CHANNEL);

	news.addEventListener('message', (event: MessageEvent<TabNews>) => {
		if (event.data.from !== TAB) {
			heard(event.data);
		}
	});

	return () => news.close();
}
