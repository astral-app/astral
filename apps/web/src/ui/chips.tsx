import { Toggle, ToggleGroup, ToggleIcon } from "@ui-sdk/solid/toggle";
import type { JSX } from "@solidjs/web";
import { For, Show, omit, type ComponentProps } from "solid-js";

export type ChipsProps = Omit<ComponentProps<typeof ToggleGroup>, "children"> & {
	options: { value: string; label: JSX.Element; icon?: () => JSX.Element }[];
};

/** Filter chips: a toggle group whose value lists the pressed chips. */
export function Chips(props: ChipsProps) {
	const rest = omit(props, "options");
	return (
		<ToggleGroup {...rest}>
			<For each={props.options}>
				{(option) => (
					<Toggle value={option.value}>
						<Show when={option.icon}>{(icon) => <ToggleIcon>{icon()()}</ToggleIcon>}</Show>
						{option.label}
					</Toggle>
				)}
			</For>
		</ToggleGroup>
	);
}
