import { dynamic } from '@solidjs/web';

import type { AddonKind } from '~/addons/types';

import { kindEntry } from './kinds';

type KindIconProps = { kind: AddonKind; class?: string };

/**
 * The icon of a kind of addon.
 * @param props The kind, and a class to size it.
 * @returns The icon.
 */
export function KindIcon(props: KindIconProps) {
	const Shape = dynamic(() => kindEntry(props.kind).icon);

	return <Shape class={props.class} />;
}
