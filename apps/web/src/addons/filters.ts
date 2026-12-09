// The listing's filters, after Unbound's (and Linear's): a field, how it matches, and the values picked.
import { type Addon, areaNames, tagsOf } from "./catalog";

export type FilterField = "tag" | "author" | "updated";
export type Operator = "any" | "all" | "none";
export type AddonFilter = { field: FilterField; operator: Operator; values: string[] };
export type FilterOption = { value: string; label: string; count?: number };

export const fields: Record<FilterField, { label: string; plural: string; multi: boolean; operators: Operator[] }> = {
	tag: { label: "Tags", plural: "tags", multi: true, operators: ["any", "all", "none"] },
	author: { label: "Author", plural: "authors", multi: true, operators: ["any", "none"] },
	updated: { label: "Updated", plural: "dates", multi: false, operators: ["any", "none"] },
};
export const fieldOrder: FilterField[] = ["tag", "author", "updated"];

/** Updated's choices, in days. */
export const updatedWindows: FilterOption[] = [
	{ value: "7", label: "Last week" },
	{ value: "30", label: "Last month" },
	{ value: "90", label: "Last 3 months" },
	{ value: "365", label: "Last year" },
];

/** Every value a field offers within these addons, with how many addons carry it. */
export function optionsFor(field: FilterField, pool: Addon[]): FilterOption[] {
	if (field === "updated") return updatedWindows;
	const counts = new Map<string, number>();
	for (const addon of pool) {
		const values = field === "tag" ? tagsOf(addon) : addon.authors.map((author) => author.name);
		for (const value of new Set(values)) counts.set(value, (counts.get(value) ?? 0) + 1);
	}
	const order = field === "tag" ? (value: string) => areaNames.indexOf(value) : () => 0;
	return [...counts]
		.map(([value, count]) => ({ value, label: value, count }))
		.sort((a, b) => order(a.value) - order(b.value) || b.count - a.count || a.label.localeCompare(b.label));
}

/** The operator in words, which changes with how many values are picked, as Linear words it. */
export function operatorLabel(filter: Pick<AddonFilter, "field" | "operator" | "values">) {
	const many = filter.values.length > 1;
	if (filter.field === "updated") return filter.operator === "none" ? "is not within" : "is within";
	if (filter.operator === "all") return "include all of";
	if (filter.operator === "none") return many ? "is none of" : "is not";
	return many ? "is any of" : "is";
}

export const removeFilter = (filters: AddonFilter[], field: FilterField) => filters.filter((filter) => filter.field !== field);

export const setOperator = (filters: AddonFilter[], field: FilterField, operator: Operator) =>
	filters.map((filter) => (filter.field === field ? { ...filter, operator } : filter));

/** Adds or removes one value; a field left with none drops its filter. */
export function toggleValue(filters: AddonFilter[], field: FilterField, value: string): AddonFilter[] {
	const existing = filters.find((filter) => filter.field === field);
	if (!existing) return [...filters, { field, operator: "any", values: [value] }];
	const picked = existing.values.includes(value);
	const values = fields[field].multi
		? picked
			? existing.values.filter((candidate) => candidate !== value)
			: [...existing.values, value]
		: picked
			? []
			: [value];
	return values.length ? filters.map((filter) => (filter === existing ? { ...filter, values } : filter)) : removeFilter(filters, field);
}

const day = 24 * 60 * 60 * 1000;

function matches(addon: Addon, filter: AddonFilter, now: number) {
	if (filter.field === "updated") {
		const within = addon.updated !== undefined && now - Date.parse(addon.updated) <= Number(filter.values[0]) * day;
		return filter.operator === "none" ? !within : within;
	}
	const have = filter.field === "tag" ? tagsOf(addon) : addon.authors.map((author) => author.name);
	const hits = filter.values.filter((value) => have.includes(value)).length;
	if (filter.operator === "all") return hits === filter.values.length;
	if (filter.operator === "none") return hits === 0;
	return hits > 0;
}

export const applyFilters = (pool: Addon[], filters: AddonFilter[], now = Date.now()) =>
	pool.filter((addon) => filters.every((filter) => matches(addon, filter, now)));

// URL form: `tags=Media,Web&tagMatch=all&authors=adrian&updated=30`. The default operator stays out of it.
const keys: Record<FilterField, [string, string]> = {
	tag: ["tags", "tagMatch"],
	author: ["authors", "authorMatch"],
	updated: ["updated", "updatedMatch"],
};
export type FilterSearch = Partial<Record<"tags" | "tagMatch" | "authors" | "authorMatch" | "updated" | "updatedMatch", string>>;

export function readFilters(search: Record<string, unknown>): FilterSearch {
	const out: FilterSearch = {};
	for (const field of fieldOrder) {
		const [list, match] = keys[field];
		// The router reads `updated=30` as a number, so numbers count as one value too.
		const raw = search[list];
		const values = typeof raw === "string" || typeof raw === "number" ? String(raw) : undefined;
		if (!values) continue;
		out[list as keyof FilterSearch] = values;
		const operator = search[match];
		if (typeof operator === "string" && fields[field].operators.includes(operator as Operator) && operator !== "any") {
			out[match as keyof FilterSearch] = operator;
		}
	}
	return out;
}

export function filtersFromSearch(search: FilterSearch): AddonFilter[] {
	return fieldOrder.flatMap((field) => {
		const [list, match] = keys[field];
		const values = [...new Set((search[list as keyof FilterSearch] ?? "").split(",").filter(Boolean))];
		return values.length ? [{ field, operator: (search[match as keyof FilterSearch] as Operator) ?? "any", values }] : [];
	});
}

export function searchFromFilters(filters: AddonFilter[]): FilterSearch {
	const out: FilterSearch = {};
	for (const field of fieldOrder) {
		const [list, match] = keys[field];
		const filter = filters.find((entry) => entry.field === field);
		out[list as keyof FilterSearch] = filter?.values.join(",");
		out[match as keyof FilterSearch] = filter && filter.operator !== "any" ? filter.operator : undefined;
	}
	return out;
}
