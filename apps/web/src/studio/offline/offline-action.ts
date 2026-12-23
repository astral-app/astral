import { DownloadIcon } from '~/ui/icons';

import type { Action } from '../commands';
import { keepEverythingOffline, offlineCopy } from './keep-offline';

const LABELS = {
	opened: 'Make available offline',
	downloading: 'Downloading for offline use…',
	everything: 'Available offline',
};
const UNAVAILABLE = {
	opened: undefined,
	downloading: 'The studio is downloading',
	everything: 'The whole studio already opens without a network',
};

/**
 * The action that downloads the whole studio.
 * @returns The action, or false where the browser cannot keep an offline copy.
 */
export function offlineAction(): Action | false {
	const copy = offlineCopy.get();

	return (
		copy !== 'none' && {
			id: 'offline',
			label: LABELS[copy],
			group: 'View',
			icon: DownloadIcon,
			unavailable: UNAVAILABLE[copy],
			run: () => void keepEverythingOffline(),
		}
	);
}
