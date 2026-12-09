import {
	SegmentedControl,
	SegmentedControlIndicator,
	SegmentedControlItem,
} from "@ui-sdk/solid/segmented-control";
import type { JSX } from "@solidjs/web";
import { For, omit, type ComponentProps } from "solid-js";

export type SegmentedProps = Omit<ComponentProps<typeof SegmentedControl>, "children"> & {
	options: { value: string; label: JSX.Element }[];
};

/** Pick one of a few options; a pill slides to the choice. */
export function Segmented(props: SegmentedProps) {
	const rest = omit(props, "options");
	return (
		<SegmentedControl {...rest}>
			<SegmentedControlIndicator />
			<For each={props.options}>
				{(option) => <SegmentedControlItem value={option.value}>{option.label}</SegmentedControlItem>}
			</For>
		</SegmentedControl>
	);
}
