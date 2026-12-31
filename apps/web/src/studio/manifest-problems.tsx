import { For, Show, createMemo } from 'solid-js';

import { manifestProblems } from './engine/tools';

/**
 * What `whizzler astral lint` would say about a manifest, shown as it is typed.
 * @param props The addon kind, the folder it would be published in and the manifest's TOML.
 * @returns The problems, or nothing when there are none.
 */
export function ManifestProblems(props: { kind: string; folder: string; text: string }) {
	const problems = createMemo(() => manifestProblems(props.kind, props.folder, props.text));

	return (
		<Show when={problems().length > 0}>
			<ul class='manifest-problems' aria-label='Manifest problems'>
				<For each={problems()}>{(problem) => <li>{problem}</li>}</For>
			</ul>
		</Show>
	);
}
