import {
	SegmentedControl,
	SegmentedControlIndicator,
	SegmentedControlItem,
} from '@ui-sdk/solid/segmented-control';
import { For, omit, type ComponentProps } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { settleRef } from './settle';

export type SegmentedProps = Omit<ComponentProps<typeof SegmentedControl>, 'children'> & {
	options: { value: string; label: JSX.Element }[];
};

/**
 * Pick one of a few options; a pill slides to the choice.
 * @param props The options and control attributes.
 * @returns The control.
 */
export function Segmented(props: SegmentedProps) {
	const rest = omit(props, 'options');

	return (
		<SegmentedControl {...rest}>
			<SegmentedControlIndicator ref={settleRef} />
			<For each={props.options}>
				{(option) => (
					<SegmentedControlItem value={option.value}>{option.label}</SegmentedControlItem>
				)}
			</For>
		</SegmentedControl>
	);
}
