// One chip per active filter, drawn as Linear draws a condition: field, operator, values and remove.
import {
	Menu,
	MenuContent,
	MenuItemIndicator,
	MenuRadioGroup,
	MenuRadioItem,
	MenuTrigger,
} from '@ui-sdk/solid/menu';
import { For, createSignal } from 'solid-js';

import { CheckIcon, XIcon } from '~/ui/icons';

import type { Addon } from './catalog';

import {
	type AddonFilter,
	fields,
	operatorLabel,
	optionsFor,
	removeFilter,
	setOperator,
} from './filters';
import { FieldIcon, FilterMenu, OptionMark } from './filter-menu';

type ChipProps = {
	filter: AddonFilter;
	filters: AddonFilter[];
	pool: Addon[];
	onChange: (filters: AddonFilter[]) => void;
};

function Chip(props: ChipProps) {
	const [open, setOpen] = createSignal(false);
	const field = () => fields[props.filter.field];

	function options() {
		const known = optionsFor(props.filter.field, props.pool);

		return props.filter.values.map(
			(value) => known.find((option) => option.value === value) ?? { value, label: value },
		);
	}

	return (
		<div class='filter-chip'>
			<span class='chip-seg chip-field'>
				<FieldIcon field={props.filter.field} />
				{field().label}
			</span>
			<Menu>
				<MenuTrigger class='chip-seg chip-op'>{operatorLabel(props.filter)}</MenuTrigger>
				<MenuContent side='bottom' align='start' sideOffset={8}>
					<MenuRadioGroup
						value={props.filter.operator}
						onValueChange={(next) =>
							props.onChange(setOperator(props.filters, props.filter.field, next))
						}
					>
						<For each={field().operators}>
							{(operator) => (
								<MenuRadioItem value={operator} closeOnSelect>
									<MenuItemIndicator>
										<CheckIcon />
									</MenuItemIndicator>
									{operatorLabel({ ...props.filter, operator })}
								</MenuRadioItem>
							)}
						</For>
					</MenuRadioGroup>
				</MenuContent>
			</Menu>
			<FilterMenu
				pool={props.pool}
				filters={props.filters}
				onChange={props.onChange}
				field={props.filter.field}
				open={open()}
				onOpenChange={setOpen}
				triggerClass='chip-seg chip-values'
				triggerLabel={`Edit ${field().label}`}
			>
				<span class='chip-marks'>
					<For each={options().slice(0, 3)}>
						{(option) => (
							<OptionMark
								field={props.filter.field}
								option={option}
								pool={props.pool}
							/>
						)}
					</For>
				</span>
				<span>
					{options().length > 2
						? `${options().length} ${field().plural}`
						: options()
								.map((option) => option.label)
								.join(', ')}
				</span>
			</FilterMenu>
			<button
				type='button'
				class='chip-seg chip-remove'
				aria-label={`Remove the ${field().label} filter`}
				onClick={() => props.onChange(removeFilter(props.filters, props.filter.field))}
			>
				<XIcon />
			</button>
		</div>
	);
}

export type FilterChipsProps = Omit<ChipProps, 'filter'>;

/**
 * The row of active filter chips.
 * @param props The filters, the addons they apply to and the change handler.
 * @returns The row.
 */
export function FilterChips(props: FilterChipsProps) {
	return (
		<div class='filter-chips'>
			{/* Keyed on the field, not the filter object, so a chip (and its open menu) survives its values changing. */}
			<For each={props.filters.map((filter) => filter.field)}>
				{(field) => (
					<Chip
						filter={props.filters.find((filter) => filter.field === field)!}
						filters={props.filters}
						pool={props.pool}
						onChange={props.onChange}
					/>
				)}
			</For>
		</div>
	);
}
