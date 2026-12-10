import './picker.css';

import { For, onSettled } from 'solid-js';

import { VARIANTS, type VariantKey } from './variant';

type PickerProps = { variant: VariantKey; pick: (id: number) => void };

/**
 * The dev bar pinned to the bottom of the window: switches layout variants by click or Alt+1…n.
 * @param props The current variant and how to pick another.
 * @returns The bar.
 */
export function VariantPicker(props: PickerProps) {
	onSettled(() => {
		function key(event: KeyboardEvent) {
			const digit = /^Digit(\d)$/.exec(event.code)?.[1];

			if (!event.altKey || event.metaKey || event.ctrlKey || !digit) {
				return;
			}

			if (!VARIANTS.some((entry) => String(entry.id) === digit)) {
				return;
			}

			event.preventDefault();
			props.pick(Number(digit));
		}

		addEventListener('keydown', key);

		return () => removeEventListener('keydown', key);
	});

	return (
		<nav class='vp' aria-label='Layout variant'>
			<span class='vp-label'>Variant</span>
			<For each={VARIANTS}>
				{(entry) => (
					<button
						type='button'
						class='vp-option'
						aria-pressed={props.variant === entry.key ? 'true' : 'false'}
						title={`Alt+${entry.id}`}
						onClick={() => props.pick(entry.id)}
					>
						<span class='vp-id'>{entry.id}</span>
						{entry.label}
					</button>
				)}
			</For>
		</nav>
	);
}
