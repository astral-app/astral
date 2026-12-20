import {
	ColorPicker,
	ColorPickerArea,
	ColorPickerAreaThumb,
	ColorPickerEyeDropper,
	ColorPickerSlider,
	ColorPickerSliderThumb,
	ColorPickerSwatchItem,
	ColorPickerSwatches,
} from '@ui-sdk/solid/color-picker';
import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { For, Show, createSignal } from 'solid-js';

import { recentColors, rememberColor } from './recent-colors';

type ColorPopoverProps = {
	value: string;
	onChange: (value: string) => void;
	label: string;
	alpha?: number;
};

const HEX_FIELD = '.color-popover-hex';

function typedHex(text: string): string | undefined {
	const digits = text.trim().replace(/^#/, '');
	const expanded = /^[0-9a-f]{3}$/i.test(digits)
		? [...digits].map((digit) => digit + digit).join('')
		: digits;

	return /^[0-9a-f]{6}$/i.test(expanded) ? `#${expanded.toUpperCase()}` : undefined;
}

function opaqueHex(value: string): string {
	return value.toUpperCase().slice(0, 7);
}

/**
 * A swatch that opens a colour picker: a saturation and brightness area, a hue slider, a hex field that is
 * focused on open, an eyedropper where the browser has one, and the colours picked last.
 * @param props The colour as `#RRGGBB`, its change handler, its label and the alpha the swatch shows.
 * @returns The swatch and its popover.
 */
export function ColorPopover(props: ColorPopoverProps) {
	const [open, setOpen] = createSignal(false);

	function changed(value: string) {
		props.onChange(opaqueHex(value));
	}

	function committed(value: string) {
		rememberColor(opaqueHex(value));
	}

	function typed(field: HTMLInputElement) {
		const hex = typedHex(field.value);

		if (!hex) {
			field.value = props.value.toUpperCase();

			return;
		}

		field.value = hex;
		props.onChange(hex);
		rememberColor(hex);
	}

	return (
		<Popover open={open()} onOpenChange={setOpen}>
			<PopoverTrigger
				class='color-popover-trigger'
				aria-label={props.label}
				style={{ '--swatch': props.value, '--swatch-alpha': String(props.alpha ?? 1) }}
			/>
			<PopoverContent
				class='color-popover'
				side='bottom'
				align='start'
				sideOffset={6}
				initialFocus={HEX_FIELD}
			>
				<ColorPicker
					value={props.value}
					space='hsv'
					format='hex'
					onValueChange={changed}
					onValueCommit={committed}
				>
					<ColorPickerArea class='color-popover-area' x='saturation' y='brightness'>
						<ColorPickerAreaThumb class='color-popover-thumb' />
					</ColorPickerArea>
					<ColorPickerSlider class='color-popover-hue' channel='hue'>
						<ColorPickerSliderThumb class='color-popover-thumb' />
					</ColorPickerSlider>
					<div class='color-popover-row'>
						<input
							class='builder-input color-popover-hex'
							aria-label={`${props.label} hex`}
							spellcheck={false}
							maxlength={9}
							value={props.value.toUpperCase()}
							onFocus={(event) => event.currentTarget.select()}
							onChange={(event) => typed(event.currentTarget)}
							onKeyDown={(event) =>
								event.key === 'Enter' && typed(event.currentTarget)
							}
						/>
						<ColorPickerEyeDropper
							class='color-popover-dropper'
							aria-label='Pick a colour from the screen'
						>
							<svg viewBox='0 0 24 24' width='16' height='16' aria-hidden='true'>
								<path
									fill='none'
									stroke='currentColor'
									stroke-width='2'
									stroke-linecap='round'
									stroke-linejoin='round'
									d='m2 22 1-1h3l9-9M3 21v-3l9-9m3 3-6-6 2.5-2.5a2.1 2.1 0 0 1 3 0l3 3a2.1 2.1 0 0 1 0 3z'
								/>
							</svg>
						</ColorPickerEyeDropper>
					</div>
					<Show when={recentColors().length > 0}>
						<ColorPickerSwatches
							class='color-popover-recent'
							aria-label='Recent colours'
						>
							<For each={recentColors()}>
								{(color) => (
									<ColorPickerSwatchItem
										class='color-popover-swatch'
										value={color}
										aria-label={color}
										title={color}
									/>
								)}
							</For>
						</ColorPickerSwatches>
					</Show>
				</ColorPicker>
			</PopoverContent>
		</Popover>
	);
}
