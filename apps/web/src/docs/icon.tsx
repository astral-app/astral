import type { JSX } from '@solidjs/web';
import { Show } from 'solid-js';

import * as icons from '~/ui/icons';

type IconComponent = (props: JSX.SvgSVGAttributes<SVGSVGElement>) => JSX.Element;
type DocIconProps = { name?: string; class?: string };

/**
 * `plug` → `PlugIcon`; frontmatter and MDX name icons from `src/ui/icons.tsx` this way.
 * @param name A kebab-case icon name.
 * @returns The icon, or nothing for an unknown name.
 */
export const iconByName = (name?: string): IconComponent | undefined =>
	name
		? (icons as Record<string, IconComponent>)[
				`${name.replace(/(^|-)(\w)/g, (_, __, char: string) => char.toUpperCase())}Icon`
			]
		: undefined;

/**
 * An icon from the site's set by its kebab-case name.
 * @param props The icon's name and class.
 * @returns The icon, or nothing when the name is unknown or missing.
 */
export function DocIcon(props: DocIconProps) {
	return (
		<Show when={iconByName(props.name)}>
			{(icon) => {
				const Icon = icon();

				return <Icon class={props.class} />;
			}}
		</Show>
	);
}
