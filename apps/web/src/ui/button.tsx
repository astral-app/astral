import { Button as ButtonPart } from "@ui-sdk/solid/button";
import { omit, type ComponentProps } from "solid-js";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "icon";

export type ButtonProps = ComponentProps<typeof ButtonPart> & {
	variant?: ButtonVariant;
	size?: "sm" | "lg";
};

/** A ui-sdk Button in astral's look. Any trigger can take the same look with `data-variant`. */
export function Button(props: ButtonProps) {
	const rest = omit(props, "variant", "size");
	return <ButtonPart data-variant={props.variant ?? "primary"} data-size={props.size} {...rest} />;
}

/** Idle and pending visuals for a button whose onClick returns a Promise. */
export function Spinner() {
	return <span class="spinner" data-show="pending" aria-hidden="true" />;
}
