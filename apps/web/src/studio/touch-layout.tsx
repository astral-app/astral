import './touch-layout.css';

import { For, createSignal, onSettled } from 'solid-js';

/** Narrower than this, the studio shows one pane at a time with tabs to switch. */
const NARROW_QUERY = '(max-width: 899px)';

export type TouchPane = 'code' | 'phone' | 'console';

const PANES: { pane: TouchPane; label: string }[] = [
	{ pane: 'code', label: 'Code' },
	{ pane: 'phone', label: 'Phone' },
	{ pane: 'console', label: 'Console' },
];

/**
 * Follows whether the window is too narrow to show the editor and phone side by side.
 * @returns Whether the window is narrow now.
 */
export function createNarrowWindow() {
	const list = typeof matchMedia === 'function' ? matchMedia(NARROW_QUERY) : undefined;
	const [narrow, setNarrow] = createSignal(list?.matches ?? false);

	onSettled(() => {
		if (!list) {
			return;
		}

		function update() {
			setNarrow(list?.matches ?? false);
		}

		list.addEventListener('change', update);

		return () => list.removeEventListener('change', update);
	});

	return narrow;
}

/**
 * The tab bar of the touch layout: picks the one pane shown on a phone or tablet.
 * @param props The shown pane and how to change it.
 * @returns The tab bar.
 */
export function TouchTabs(props: { pane: TouchPane; onPane: (pane: TouchPane) => void }) {
	return (
		<nav class='pg-touch-tabs' aria-label='Studio panes'>
			<For each={PANES}>
				{(entry) => (
					<button
						type='button'
						aria-pressed={props.pane === entry.pane ? 'true' : 'false'}
						onClick={() => props.onPane(entry.pane)}
					>
						{entry.label}
					</button>
				)}
			</For>
		</nav>
	);
}
