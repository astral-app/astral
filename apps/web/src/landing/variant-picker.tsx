// Design review aid: floating pills that flip through candidate designs. Remove once one is chosen.
import { createSignal, onSettled } from "solid-js";
import { ChevronLeftIcon, ChevronRightIcon } from "~/ui/icons";

type Option = { key: string; label: string };

/** The picked option's index, read from `?<param>=key` or the last pick after hydration, so the prerendered page stays the first. */
export function useVariant(param: string, options: readonly Option[]) {
	const storageKey = `astral-${param}`;
	const [index, setIndex] = createSignal(0);
	onSettled(() => {
		const key = new URLSearchParams(location.search).get(param) ?? localStorage.getItem(storageKey);
		const found = options.findIndex((option) => option.key === key);
		if (found > 0) setIndex(found);
	});
	const pick = (next: number) => {
		setIndex(next);
		localStorage.setItem(storageKey, options[next].key);
	};
	return [index, pick] as const;
}

export function VariantPicker(props: { label: string; options: readonly Option[]; index: number; onPick: (index: number) => void }) {
	const step = (by: number) => props.onPick((props.index + by + props.options.length) % props.options.length);
	return (
		<div class="variant-picker" role="group" aria-label={props.label}>
			<button type="button" data-variant="icon" aria-label={`Previous ${props.label.toLowerCase()} variant`} onClick={() => step(-1)}>
				<ChevronLeftIcon />
			</button>
			<span class="variant-current" aria-live="polite">
				<small>
					{props.label} {props.index + 1}/{props.options.length}
				</small>
				{props.options[props.index].label}
			</span>
			<button type="button" data-variant="icon" aria-label={`Next ${props.label.toLowerCase()} variant`} onClick={() => step(1)}>
				<ChevronRightIcon />
			</button>
		</div>
	);
}
