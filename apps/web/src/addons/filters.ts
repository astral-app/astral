// The listing's filters, after Unbound's (and Linear's): a field, how it matches, and the values picked.
import { type Addon, areaNames, tagsOf } from './catalog';

export type FilterField = 'tag' | 'author' | 'updated';
export type Operator = 'any' | 'all' | 'none';
export type AddonFilter = { field: FilterField; operator: Operator; values: string[] };
export type FilterOption = { value: string; label: string; count?: number };

export type FieldSpec = { label: string; plural: string; multi: boolean; operators: Operator[] };

export const fields: Record<FilterField, FieldSpec> = {
	tag: { label: 'Tags', plural: 'tags', multi: true, operators: ['any', 'all', 'none'] },
	author: { label: 'Author', plural: 'authors', multi: true, operators: ['any', 'none'] },
	updated: { label: 'Updated', plural: 'dates', multi: false, operators: ['any', 'none'] },
};
export const fieldOrder: FilterField[] = ['tag', 'author', 'updated'];

/** Updated's choices, in days. */
export const updatedWindows: FilterOption[] = [
	{ value: '7', label: 'Last week' },
	{ value: '30', label: 'Last month' },
	{ value: '90', label: 'Last 3 months' },
	{ value: '365', label: 'Last year' },
];

/**
 * Every value a field offers within these addons, with how many addons carry it.
 * @param field The field.
 * @param pool The addons to read values from.
 * @returns The options, in area order for tags and by count otherwise.
 */
export function optionsFor(field: FilterField, pool: Addon[]): FilterOption[] {
	if (field === 'updated') {
		return updatedWindows;
	}

	const counts = new Map<string, number>();

	for (const addon of pool) {
		const values = field === 'tag' ? tagsOf(addon) : addon.authors.map((author) => author.name);

		for (const value of new Set(values)) counts.set(value, (counts.get(value) ?? 0) + 1);
	}

	const order = field === 'tag' ? (value: string) => areaNames.indexOf(value) : () => 0;

	return [...counts]
		.map(([value, count]) => ({ value, label: value, count }))
		.sort(
			(a, b) =>
				order(a.value) - order(b.value) ||
				b.count - a.count ||
				a.label.localeCompare(b.label),
		);
}

/**
 * The operator in words, which changes with how many values are picked, as Linear words it.
 * @param filter The filter's field, operator and values.
 * @returns The phrase, such as `is any of`.
 */
export function operatorLabel(filter: Pick<AddonFilter, 'field' | 'operator' | 'values'>) {
	const many = filter.values.length > 1;

	if (filter.field === 'updated') {
		return filter.operator === 'none' ? 'is not within' : 'is within';
	}

	if (filter.operator === 'all') {
		return 'include all of';
	}

	if (filter.operator === 'none') {
		return many ? 'is none of' : 'is not';
	}

	return many ? 'is any of' : 'is';
}

/**
 * Drops a field's filter.
 * @param filters The current filters.
 * @param field The field to drop.
 * @returns The filters without that field.
 */
export const removeFilter = (filters: AddonFilter[], field: FilterField) =>
	filters.filter((filter) => filter.field !== field);

/**
 * Changes how a field's filter matches.
 * @param filters The current filters.
 * @param field The field to change.
 * @param operator The new operator.
 * @returns The filters with that field's operator replaced.
 */
export const setOperator = (filters: AddonFilter[], field: FilterField, operator: Operator) =>
	filters.map((filter) => (filter.field === field ? { ...filter, operator } : filter));

/**
 * Adds or removes one value; a field left with none drops its filter.
 * @param filters The current filters.
 * @param field The value's field.
 * @param value The value to toggle.
 * @returns The updated filters.
 */
export function toggleValue(
	filters: AddonFilter[],
	field: FilterField,
	value: string,
): AddonFilter[] {
	const existing = filters.find((filter) => filter.field === field);

	if (!existing) {
		return [...filters, { field, operator: 'any', values: [value] }];
	}

	const picked = existing.values.includes(value);
	const values = fields[field].multi
		? picked
			? existing.values.filter((candidate) => candidate !== value)
			: [...existing.values, value]
		: picked
			? []
			: [value];

	return values.length
		? filters.map((filter) => (filter === existing ? { ...filter, values } : filter))
		: removeFilter(filters, field);
}

const day = 24 * 60 * 60 * 1000;

function matches(addon: Addon, filter: AddonFilter, now: number) {
	if (filter.field === 'updated') {
		const within =
			addon.updated !== undefined &&
			now - Date.parse(addon.updated) <= Number(filter.values[0]) * day;

		return filter.operator === 'none' ? !within : within;
	}

	const have =
		filter.field === 'tag' ? tagsOf(addon) : addon.authors.map((author) => author.name);
	const hits = filter.values.filter((value) => have.includes(value)).length;

	if (filter.operator === 'all') {
		return hits === filter.values.length;
	}

	if (filter.operator === 'none') {
		return hits === 0;
	}

	return hits > 0;
}

/**
 * Keeps the addons every filter matches.
 * @param pool The addons to filter.
 * @param filters The filters to apply.
 * @param now The time `updated` windows count back from.
 * @returns The matching addons.
 */
export const applyFilters = (pool: Addon[], filters: AddonFilter[], now = Date.now()) =>
	pool.filter((addon) => filters.every((filter) => matches(addon, filter, now)));

// URL form: `tags=Media,Web&tagMatch=all&authors=adrian&updated=30`. The default operator stays out of it.
const keys: Record<FilterField, [string, string]> = {
	tag: ['tags', 'tagMatch'],
	author: ['authors', 'authorMatch'],
	updated: ['updated', 'updatedMatch'],
};

export type FilterSearch = Partial<
	Record<'tags' | 'tagMatch' | 'authors' | 'authorMatch' | 'updated' | 'updatedMatch', string>
>;

/** A search value as the router parses it from the query string. */
export type SearchValue =
	| string
	| number
	| boolean
	| null
	| undefined
	| SearchValue[]
	| { [key: string]: SearchValue };
export type RawSearch = Record<string, SearchValue>;

/**
 * The filter params of a raw search, with unknown operators dropped.
 * @param search The raw search params.
 * @returns The filter params.
 */
export function readFilters(search: RawSearch): FilterSearch {
	const out: FilterSearch = {};

	for (const field of fieldOrder) {
		const [list, match] = keys[field];
		// The router reads `updated=30` as a number, so numbers count as one value too.
		const raw = search[list];
		const values = typeof raw === 'string' || typeof raw === 'number' ? String(raw) : undefined;

		if (!values) {
			continue;
		}

		out[list as keyof FilterSearch] = values;
		const operator = search[match];

		if (
			typeof operator === 'string' &&
			fields[field].operators.includes(operator as Operator) &&
			operator !== 'any'
		) {
			out[match as keyof FilterSearch] = operator;
		}
	}

	return out;
}

/**
 * Turns filter params back into filters.
 * @param search The filter params.
 * @returns One filter per field that has values.
 */
export function filtersFromSearch(search: FilterSearch): AddonFilter[] {
	return fieldOrder.flatMap((field) => {
		const [list, match] = keys[field];
		const values = [
			...new Set((search[list as keyof FilterSearch] ?? '').split(',').filter(Boolean)),
		];

		return values.length
			? [
					{
						field,
						operator: (search[match as keyof FilterSearch] as Operator) ?? 'any',
						values,
					},
				]
			: [];
	});
}

/**
 * Turns filters into search params, clearing fields without a filter.
 * @param filters The filters.
 * @returns The filter params.
 */
export function searchFromFilters(filters: AddonFilter[]): FilterSearch {
	const out: FilterSearch = {};

	for (const field of fieldOrder) {
		const [list, match] = keys[field];
		const filter = filters.find((entry) => entry.field === field);

		out[list as keyof FilterSearch] = filter?.values.join(',');
		out[match as keyof FilterSearch] =
			filter && filter.operator !== 'any' ? filter.operator : undefined;
	}

	return out;
}
