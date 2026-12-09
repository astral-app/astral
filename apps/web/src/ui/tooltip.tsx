import { Tooltip as TooltipRoot, TooltipContent, TooltipTrigger } from "@ui-sdk/solid/tooltip";
import type { JSX } from "@solidjs/web";
import { omit, type ComponentProps } from "solid-js";

export type TooltipProps = Omit<ComponentProps<typeof TooltipTrigger>, "children"> & {
	/** Plain text only: a tooltip can't take focus. */
	label: string;
	side?: ComponentProps<typeof TooltipContent>["side"];
	children: JSX.Element;
};

/** A short hint on hover and focus. The trigger is a button; give it `data-variant` to look like one. */
export function Tooltip(props: TooltipProps) {
	const rest = omit(props, "label", "side", "children");
	return (
		<TooltipRoot>
			<TooltipTrigger {...rest}>{props.children}</TooltipTrigger>
			<TooltipContent side={props.side ?? "top"} sideOffset={8}>
				{props.label}
			</TooltipContent>
		</TooltipRoot>
	);
}
