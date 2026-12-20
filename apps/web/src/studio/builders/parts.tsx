import type { JSX } from '@solidjs/web';
import { Show } from 'solid-js';

import { argbHex, cssColor, parseArgb, rgbHex } from '~/studio/colors';
import { ResetIcon, XIcon } from '~/ui/icons';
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
type FieldProps = {
	label: JSX.Element;
	stacked?: boolean;
	reset?: () => void;
	changed?: boolean;
	children: JSX.Element;
};
type DetailsProps = { addon: Editable };
type ColorInputProps = {
	value: string;
	onChange: (value: string) => void;
	keepAlpha?: boolean;
	label?: string;
	reset?: string;
};
type RangeProps = {
	value: number;
	onChange: (value: number) => void;
	min?: number;
	max?: number;
	step?: number;
	label?: string;
	reset?: number;
};
type SwatchProps = { argb: string | undefined };
type RemoveButtonProps = { label: string; onClick: () => void };
type ResetButtonProps = { label: string; changed: boolean; onReset: () => void };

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
			<Show when={props.reset}>
				{(reset) => (
					<ResetButton
						label={`Reset ${typeof props.label === 'string' ? props.label.toLowerCase() : 'value'}`}
						changed={props.changed ?? true}
						onReset={reset()}
					/>
				)}
			</Show>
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

	function apply(rgb: string): boolean {
		const next = parseArgb(rgb);

		if (!next) {
			return false;
		}

		props.onChange(
			props.keepAlpha
				? argbHex({ ...next, a: parseArgb(props.value)?.a ?? 255 })
				: `#${rgb.replace(/^#/, '')}`.toUpperCase(),
		);

		return true;
	}

	function typed(event: Event & { currentTarget: HTMLInputElement }) {
		const field = event.currentTarget;

		if (!apply(expandShortHex(field.value.trim()))) {
			field.value = shown().toUpperCase();
		}
	}

	const input = (
		<span class='builder-color-pair'>
			<input
				class='builder-color'
				type='color'
				aria-label={props.label ?? 'Colour'}
				value={shown()}
				onInput={(event) => apply(event.currentTarget.value)}
			/>
			<input
				class='builder-input builder-hex'
				aria-label={`${props.label ?? 'Colour'} hex`}
				spellcheck={false}
				maxlength={7}
				value={shown().toUpperCase()}
				onChange={typed}
				onKeyDown={(event) => event.key === 'Enter' && event.currentTarget.blur()}
			/>
		</span>
	);

	return (
		<Show when={props.reset !== undefined} fallback={input}>
			<span class='builder-color-reset'>
				{input}
				<ResetButton
					label={`Reset ${(props.label ?? 'colour').toLowerCase()}`}
					changed={props.value.toUpperCase() !== (props.reset ?? '').toUpperCase()}
					onReset={() => props.onChange(props.reset ?? props.value)}
				/>
			</span>
		</Show>
	);
}

function expandShortHex(text: string): string {
	const digits = text.replace(/^#/, '');

	return /^[0-9a-f]{3}$/i.test(digits)
		? [...digits].map((digit) => digit + digit).join('')
		: digits;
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
			<Show when={props.reset !== undefined}>
				<ResetButton
					label={`Reset ${(props.label ?? 'value').toLowerCase()}`}
					changed={Math.abs(props.value - (props.reset ?? props.value)) > 1e-9}
					onReset={() => props.onChange(props.reset ?? props.value)}
				/>
			</Show>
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

/**
 * Puts a builder control back to its default; disabled while the control already holds it.
 * @param props What it resets, for its label, whether the value differs from the default, and the handler.
 * @returns The button.
 */
export function ResetButton(props: ResetButtonProps) {
	return (
		<Button
			class='builder-reset'
			variant='icon'
			type='button'
			aria-label={props.label}
			title={props.label}
			disabled={!props.changed}
			onClick={(event: MouseEvent) => {
				event.preventDefault();
				props.onReset();
			}}
		>
			<ResetIcon />
		</Button>
	);
}
