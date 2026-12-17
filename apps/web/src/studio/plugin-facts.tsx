import { Show } from 'solid-js';

import type { Session } from './session';

import { CompatStatus } from './compat-status';

function kilobytes(bytes: number): string {
	return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`;
}

function duration(milliseconds: number): string {
	const microseconds = Math.round(milliseconds * 1000);

	if (microseconds < 2) {
		return '< 2 µs';
	}

	return milliseconds < 1 ? `${microseconds} µs` : `${milliseconds.toFixed(1)} ms`;
}

/**
 * The plugin's Discord compatibility per channel and the size and load time of its bytecode, beside the editor's tabs.
 * @param props The session.
 * @returns The facts.
 */
export function PluginFacts(props: { session: Session }) {
	return (
		<div class='plugin-facts'>
			<CompatStatus source={props.session.source} />
			<Show when={props.session.bytecode}>
				{(cost) => (
					<span
						class='plugin-bytecode'
						title='Stripped Pluto bytecode as astral sign ships it, and how long it takes to load in this browser'
					>
						{kilobytes(cost().bytecode)} bytecode · {duration(cost().loadMs)} load
					</span>
				)}
			</Show>
		</div>
	);
}
