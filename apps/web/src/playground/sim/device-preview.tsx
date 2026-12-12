import { Match, Switch, createEffect, createSignal } from 'solid-js';

import { phoenixPreview, type PhoenixNode, type PreviewKind } from '~/playground/engine/preview';
import type { JsonValue } from '~/server/sync';

import { PhoenixScreen } from './phoenix-view';

export type DevicePreviewProps = { kind: PreviewKind; spec: JsonValue; label: string };

/**
 * A sheet or toast drawn from the node tree astral's core would send to Discord.
 * @param props What it is, the spec the plugin passed, and its caption.
 * @returns The preview.
 */
export function DevicePreview(props: DevicePreviewProps) {
	const [node, setNode] = createSignal<PhoenixNode | null>(null);
	const [failure, setFailure] = createSignal<string | null>(null);

	createEffect(
		() => [props.kind, JSON.stringify(props.spec)] as const,
		([kind, spec]) => {
			setFailure(null);
			phoenixPreview(kind, JSON.parse(spec) as JsonValue)
				.then(setNode)
				.catch((error: Error) => setFailure(error.message));
		},
	);

	return (
		<figure class={['device-preview', `device-preview-${props.kind}`]}>
			<figcaption class='console-muted'>{props.label}</figcaption>
			<Switch fallback={<div class='console-muted'>Loading the device renderer…</div>}>
				<Match when={failure()}>
					{(message) => <div class='console-muted'>Could not draw it: {message()}</div>}
				</Match>
				<Match when={node()}>
					{(built) => (
						<div class='device-frame'>
							<PhoenixScreen node={built()} />
						</div>
					)}
				</Match>
			</Switch>
		</figure>
	);
}
