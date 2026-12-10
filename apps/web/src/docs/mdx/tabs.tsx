import { For, createSignal, onSettled } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { Tabs as TabsRoot, TabsList, TabsPanel, TabsTab } from '~/ui/tabs';

// Tabs sharing a `groupId` switch together across the site, and the choice is remembered.
const [chosen, setChosen] = createSignal<Record<string, string>>({});
const storageKey = (group: string) => `astral-docs-tab:${group}`;

type TabsProps = {
	items: string[];
	groupId?: string;
	defaultValue?: string;
	children: JSX.Element;
};
type TabProps = { value: string; children: JSX.Element };

/**
 * `<Tabs items={["iOS", "Android"]} groupId="platform">` with a `<Tab value="iOS">` per item.
 * @param props The tab names, the group they sync with and the panels.
 * @returns The tabs.
 */
export function Tabs(props: TabsProps) {
	const [local, setLocal] = createSignal<string>();

	function value(): string {
		const picked = (props.groupId ? chosen()[props.groupId] : local()) ?? props.defaultValue;

		return picked && props.items.includes(picked) ? picked : props.items[0];
	}

	onSettled(() => {
		if (!props.groupId) return;

		const saved = localStorage.getItem(storageKey(props.groupId));

		if (saved && !chosen()[props.groupId]) {
			setChosen((all) => ({ ...all, [props.groupId!]: saved }));
		}
	});

	function pick(next: string): void {
		if (!props.groupId) {
			setLocal(next);

			return;
		}

		setChosen((all) => ({ ...all, [props.groupId!]: next }));
		localStorage.setItem(storageKey(props.groupId), next);
	}

	return (
		<TabsRoot class='doc-tabs' value={value()} onValueChange={(next) => next && pick(next)}>
			<TabsList class='doc-tabs-list' aria-label={props.groupId ?? 'Tabs'}>
				<For each={props.items}>{(item) => <TabsTab value={item}>{item}</TabsTab>}</For>
			</TabsList>
			{props.children}
		</TabsRoot>
	);
}

/**
 * One panel of `<Tabs>`.
 * @param props The tab it belongs to and its content.
 * @returns The panel.
 */
export function Tab(props: TabProps) {
	return (
		<TabsPanel class='doc-tab' value={props.value}>
			{props.children}
		</TabsPanel>
	);
}
