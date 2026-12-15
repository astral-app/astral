import table from './phoenix-props.toml';

export type PropType = 'boolean' | 'number' | 'string' | 'table';

const generated = table as { kinds: string[]; props: Record<string, PropType[]> };

export const NATIVE_KINDS: readonly string[] = generated.kinds;

export const PROP_NAMES: readonly string[] = Object.keys(generated.props);

/**
 * The value types Phoenix was seen sending for a property, from Discord's binary and captured screens.
 * @param name The property name.
 * @returns The types, empty when no captured screen sets it.
 */
export function propTypes(name: string): readonly PropType[] {
	return generated.props[name] ?? [];
}

/**
 * The value a newly added property starts with.
 * @param name The property name.
 * @returns A starting value of its first known type.
 */
export function startingValue(name: string): unknown {
	switch (propTypes(name)[0]) {
		case 'boolean':
			return false;
		case 'number':
			return 0;
		case 'table':
			return [];
		default:
			return '';
	}
}
