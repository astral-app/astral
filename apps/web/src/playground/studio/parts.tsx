import type { JSX } from '@solidjs/web';
import { Show } from 'solid-js';

import { argbHex, cssColor, parseArgb, rgbHex } from '~/playground/colors';
import { XIcon } from '~/ui/icons';
import { Button } from '~/ui';

import { edit, type Editable } from './editable';

type SectionProps = {
	title: string;
	help?: string;
	/** A short readout beside the title, like a count. */
	meta?: string;
	/** Spans every column of the builder. */
	wide?: boolean;
	children: JSX.Element;
};
type FieldProps = { label: JSX.Element; stacked?: boolean; children: JSX.Element };
type DetailsProps = { addon: Editable };
type ColorInputProps = {
	value: string;
	onChange: (value: string) => void;
	keepAlpha?: boolean;
	label?: string;
};
type RangeProps = {
	value: number;
	onChange: (value: number) => void;
	min?: number;
	max?: number;
	step?: number;
	label?: string;
};
type SwatchProps = { argb: string | undefined };
type RemoveButtonProps = { label: string; onClick: () => void };

/**
 * A titled group of builder controls.
 * @param props The title, an optional help line and readout, whether it spans the builder, and the controls.
 * @returns The section.
 */
export function Section(props: SectionProps) {
	return (
		<section class={['builder-section', { wide: props.wide }]}>
			<header class='builder-section-head'>
				<h3>{props.title}</h3>
				<Show when={props.meta}>
					<span class='builder-meta'>{props.meta}</span>
				</Show>
			</header>
			<Show when={props.help}>
				<p class='builder-help'>{props.help}</p>
			</Show>
			{props.children}
		</section>
	);
}

/**
 * A label beside its control, or above it when stacked.
 * @param props The label, whether it sits above the control, and the control.
 * @returns The field.
 */
export function Field(props: FieldProps) {
	return (
		<label class={['builder-field', { stacked: props.stacked }]}>
			<span class='builder-label'>{props.label}</span>
			{props.children}
		</label>
	);
}

/**
 * The name, version and description every addon has.
 * @param props The addon, a store made by `editable`.
 * @returns The details section.
 */
export function Details(props: DetailsProps) {
	return (
		<Section title='Details' wide>
			<div class='builder-details'>
				<DetailFields addon={props.addon} />
			</div>
		</Section>
	);
}

/** Name, version and description, each labelled above its input. */
function DetailFields(props: DetailsProps) {
	return (
		<>
			<Field label='Name' stacked>
				<input
					class='builder-input'
					value={props.addon.name}
					onInput={(event) =>
						edit(props.addon, (addon) => (addon.name = event.currentTarget.value))
					}
				/>
			</Field>
			<Field label='Version' stacked>
				<input
					class='builder-input'
					value={props.addon.version}
					onInput={(event) =>
						edit(props.addon, (addon) => (addon.version = event.currentTarget.value))
					}
				/>
			</Field>
			<Field label='Description' stacked>
				<input
					class='builder-input'
					value={props.addon.description}
					onInput={(event) =>
						edit(
							props.addon,
							(addon) => (addon.description = event.currentTarget.value),
						)
					}
				/>
			</Field>
		</>
	);
}

/**
 * A native colour picker over RRGGBB or AARRGGBB text.
 * @param props The colour, its change handler, and whether to keep the colour's alpha.
 * @returns The colour input.
 */
export function ColorInput(props: ColorInputProps) {
	function shown(): string {
		const color = parseArgb(props.value);

		return color ? rgbHex(color) : '#5865f2';
	}

	function picked(event: InputEvent & { currentTarget: HTMLInputElement }) {
		const next = parseArgb(event.currentTarget.value);

		if (!next) {
			return;
		}

		props.onChange(
			props.keepAlpha
				? argbHex({ ...next, a: parseArgb(props.value)?.a ?? 255 })
				: event.currentTarget.value.toUpperCase(),
		);
	}

	return (
		<input
			class='builder-color'
			type='color'
			aria-label={props.label ?? 'Colour'}
			value={shown()}
			onInput={picked}
		/>
	);
}

/**
 * A slider with its value read out beside it.
 * @param props The value, its change handler and the range, 0 to 1 by default.
 * @returns The range.
 */
export function Range(props: RangeProps) {
	return (
		<span class='builder-range'>
			<input
				type='range'
				aria-label={props.label}
				min={props.min ?? 0}
				max={props.max ?? 1}
				step={props.step ?? 0.05}
				value={props.value}
				onInput={(event) => props.onChange(event.currentTarget.valueAsNumber)}
			/>
			<span class='builder-readout'>{props.value.toFixed(2)}</span>
		</span>
	);
}

/**
 * A chip of colour, over a checkerboard so alpha shows.
 * @param props The AARRGGBB colour.
 * @returns The swatch.
 */
export function Swatch(props: SwatchProps) {
	function background(): string | undefined {
		const color = parseArgb(props.argb);

		return color ? cssColor(color) : undefined;
	}

	return (
		<span
			class='builder-swatch'
			title={props.argb ?? ''}
			style={{ '--swatch': background() }}
		/>
	);
}

/**
 * A small round button that removes a row.
 * @param props What it removes, for its label, and the handler.
 * @returns The button.
 */
export function RemoveButton(props: RemoveButtonProps) {
	return (
		<Button
			class='builder-remove'
			variant='icon'
			aria-label={props.label}
			onClick={() => props.onClick()}
		>
			<XIcon />
		</Button>
	);
}
