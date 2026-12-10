import { createSignal } from 'solid-js';

/** Layout trials for the playground. Delete an entry and its folder in `variants/` once one wins. */
export const VARIANTS = [
	{ id: 1, key: 'tree', label: 'File tree' },
	{ id: 2, key: 'switcher', label: 'No sidebar' },
	{ id: 3, key: 'quick', label: 'Quick open' },
] as const;

export type VariantKey = (typeof VARIANTS)[number]['key'];

const STORAGE_KEY = 'astral.playground.variant';

/** The variant a number names, if any. */
function byId(value: string | null): VariantKey | undefined {
	return VARIANTS.find((entry) => String(entry.id) === value)?.key;
}

/** The shipped default until one variant wins: No sidebar. */
const DEFAULT: VariantKey = 'switcher';

/** Whether the picker shows: in dev, or when a `?variant=` link asks for a trial. */
export const showPicker =
	import.meta.env.DEV || new URLSearchParams(location.search).has('variant');

/** The variant from `?variant=`, then this browser's last pick, then the default. */
function initial(): VariantKey {
	let stored: string | null = null;

	try {
		stored = localStorage.getItem(STORAGE_KEY);
	} catch {
		stored = null;
	}

	return (
		byId(new URLSearchParams(location.search).get('variant')) ??
		(showPicker ? byId(stored) : undefined) ??
		DEFAULT
	);
}

/**
 * The picked layout variant, kept in localStorage and in the URL so a variant can be linked.
 * @returns A getter for the variant and a setter that takes its number.
 */
export function createVariant() {
	const [variant, setVariant] = createSignal<VariantKey>(initial());

	function pick(id: number) {
		const key = byId(String(id));

		if (!key) {
			return;
		}

		setVariant(key);

		try {
			localStorage.setItem(STORAGE_KEY, String(id));
		} catch {
			// Private windows can refuse storage; the URL still carries the pick.
		}

		const url = new URL(location.href);

		url.searchParams.set('variant', String(id));
		history.replaceState(history.state, '', url);
	}

	return { variant, pick };
}
