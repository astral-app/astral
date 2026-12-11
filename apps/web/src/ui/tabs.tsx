import { TabsIndicator, TabsList as TabsListPart } from '@ui-sdk/solid/tabs';
import { omit, type ComponentProps } from 'solid-js';

import { settleRef } from './settle';

export { Tabs, TabsPanel, TabsTab } from '@ui-sdk/solid/tabs';

/**
 * A tab list with the sliding indicator built in.
 * @param props The tab list's attributes and tabs.
 * @returns The tab list.
 */
export function TabsList(props: ComponentProps<typeof TabsListPart>) {
	const rest = omit(props, 'children');

	return (
		<TabsListPart {...rest}>
			{props.children}
			<TabsIndicator ref={settleRef} />
		</TabsListPart>
	);
}
