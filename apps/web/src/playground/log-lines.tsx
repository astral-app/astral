import { For, Show } from 'solid-js';

import type { PhoneLine } from './device-log';

import { SdkText } from './sdk-text';

type LogLinesProps = { lines: PhoneLine[]; empty: string; reveal: (line: number) => void };

/**
 * Lines an addon logged, linking the ones that name a source line to the editor.
 * @param props The lines, what to say when there are none, and how to jump to a line.
 * @returns The lines.
 */
export function LogLines(props: LogLinesProps) {
	return (
		<For
			each={props.lines}
			keyed={(entry) => entry.id}
			fallback={<div class='console-empty'>{props.empty}</div>}
		>
			{(entry) => (
				<Show
					when={entry().source}
					fallback={
						<pre class='console-pre phone-line'>
							<SdkText text={entry().text} />
						</pre>
					}
				>
					{(source) => (
						<button
							class='problem-row phone-line'
							type='button'
							onClick={() => props.reveal(source())}
						>
							<span class='problem-line'>main.lua:{source()}</span>
							<span class='problem-message'>{entry().text}</span>
						</button>
					)}
				</Show>
			)}
		</For>
	);
}
