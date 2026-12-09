// Unbound's (and Linear's) filter menu: pick a field, then tick its values; typing at the top searches every value.
import type { JSX } from "@solidjs/web";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList, CommandPage } from "@ui-sdk/solid/command";
import { Popover, PopoverContent, PopoverTrigger } from "@ui-sdk/solid/popover";
import { For, Show, createSignal } from "solid-js";
import { CheckIcon, ChevronLeftIcon, ChevronRightIcon, ClockIcon, TagIcon, UserIcon } from "~/ui/icons";
import { Avatar } from "./card";
import type { Addon } from "./catalog";
import { type AddonFilter, type FilterField, type FilterOption, fieldOrder, fields, optionsFor, toggleValue } from "./filters";

export function FieldIcon(props: { field: FilterField }) {
	return props.field === "tag" ? <TagIcon /> : props.field === "author" ? <UserIcon /> : <ClockIcon />;
}

/** A value's picture: a tag's colour, an author's initial or a clock. */
export function OptionMark(props: { field: FilterField; option: FilterOption; pool: Addon[] }) {
	const author = () => props.pool.flatMap((addon) => addon.authors).find((entry) => entry.name === props.option.value);
	return (
		<Show when={props.field === "tag"} fallback={<Show when={author()} fallback={<ClockIcon class="opt-clock" />}>{(entry) => <Avatar author={entry()} />}</Show>}>
			<span class="opt-dot" data-tag={props.option.value} />
		</Show>
	);
}

export type FilterMenuProps = {
	pool: Addon[];
	filters: AddonFilter[];
	onChange: (filters: AddonFilter[]) => void;
	/** Opens straight into one field's values, as a chip's value segment does. */
	field?: FilterField;
	open: boolean;
	onOpenChange: (open: boolean) => void;
	triggerClass?: string;
	triggerLabel: string;
	triggerVariant?: string;
	children: JSX.Element;
};

export function FilterMenu(props: FilterMenuProps) {
	const [pages, setPages] = createSignal<string[]>(props.field ? [props.field] : []);
	const [query, setQuery] = createSignal("");
	let outer!: HTMLDivElement;
	let inner!: HTMLDivElement;

	// The popover's height follows its content: a resize observer feeds the outer box, which transitions.
	const morph = (el: HTMLDivElement) => {
		inner = el;
		let first = true;
		new ResizeObserver(() => {
			outer.toggleAttribute("data-instant", first);
			outer.style.height = `${inner.offsetHeight}px`;
			first = false;
		}).observe(el);
	};

	/** Swaps views with a short slide and blur, forward from the right and back from the left. */
	const go = (next: string[]) => {
		const forward = next.length > pages().length;
		setPages(next);
		if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
		inner.animate(
			[
				{ opacity: 0, filter: "blur(4px)", translate: `${forward ? 14 : -14}px 0` },
				{ opacity: 1, filter: "blur(0)", translate: "0 0" },
			],
			{ duration: 260, easing: "cubic-bezier(0.16, 1, 0.3, 1)" },
		);
	};
	const picked = (field: FilterField) => props.filters.find((filter) => filter.field === field)?.values ?? [];

	const changeOpen = (next: boolean) => {
		props.onOpenChange(next);
		if (next) return;
		setPages(props.field ? [props.field] : []);
		setQuery("");
	};

	const run = (value: string) => {
		const [, field, option] = /^v:(\w+):(.*)$/.exec(value) ?? [];
		if (!field) return;
		props.onChange(toggleValue(props.filters, field as FilterField, option));
		if (!fields[field as FilterField].multi) changeOpen(false);
	};

	const ValueItem = (item: { field: FilterField; option: FilterOption; prefixed?: boolean }) => (
		<CommandItem
			value={`v:${item.field}:${item.option.value}${item.prefixed ? ":" : ""}`}
			label={item.prefixed ? `${fields[item.field].label} ${item.option.label}` : item.option.label}
			onSelect={(event) => {
				event.preventDefault();
				run(`v:${item.field}:${item.option.value}`);
			}}
		>
			<span class="opt-check" data-checked={picked(item.field).includes(item.option.value) || undefined}>
				<CheckIcon />
			</span>
			<OptionMark field={item.field} option={item.option} pool={props.pool} />
			<span class="opt-label">
				<Show when={item.prefixed}>
					<small>{fields[item.field].label} ›</small>
				</Show>
				{item.option.label}
			</span>
			<Show when={item.option.count}>
				<span class="opt-count">{item.option.count}</span>
			</Show>
		</CommandItem>
	);

	const field = () => pages().at(-1) as FilterField | undefined;

	return (
		<Popover open={props.open} onOpenChange={changeOpen}>
			<PopoverTrigger class={props.triggerClass} data-variant={props.triggerVariant} aria-label={props.triggerLabel}>
				{props.children}
			</PopoverTrigger>
			<PopoverContent class="filter-pop" side="bottom" align="start" sideOffset={8}>
				<Command
					pages={pages()}
					onPagesChange={(next) => (props.field ? undefined : go(next))}
					query={query()}
					onQueryChange={setQuery}
					filter="contains"
					autoHighlight
					loop
				>
					<div class="filter-head">
						<Show when={pages().length > 0 && !props.field}>
							<button type="button" class="filter-back" aria-label="Back to filters" onClick={() => go([])}>
								<ChevronLeftIcon />
							</button>
						</Show>
						<CommandInput aria-label="Search filters" placeholder={field() ? `Search ${fields[field()!].plural}…` : "Filter…"} />
					</div>
					<CommandEmpty class="filter-empty">No matches</CommandEmpty>
					<div class="filter-morph" ref={outer}>
					<div ref={morph}>
					<CommandList class="filter-list" data-view={field() ?? "root"}>
						<CommandPage>
							<For each={fieldOrder}>
								{(entry) => (
									<CommandItem value={`f:${entry}`} label={fields[entry].label} page={entry}>
										<span class="opt-field">
											<FieldIcon field={entry} />
										</span>
										<span class="opt-label">{fields[entry].label}</span>
										<ChevronRightIcon class="opt-go" />
									</CommandItem>
								)}
							</For>
							<Show when={query().trim()}>
								<For each={fieldOrder}>
									{(entry) => <For each={optionsFor(entry, props.pool)}>{(option) => <ValueItem field={entry} option={option} prefixed />}</For>}
								</For>
							</Show>
						</CommandPage>
						<For each={fieldOrder}>
							{(entry) => (
								<CommandPage value={entry}>
									<For each={optionsFor(entry, props.pool)}>{(option) => <ValueItem field={entry} option={option} />}</For>
								</CommandPage>
							)}
						</For>
					</CommandList>
					</div>
					</div>
				</Command>
			</PopoverContent>
		</Popover>
	);
}
