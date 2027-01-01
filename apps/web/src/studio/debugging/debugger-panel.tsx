import { For, Show } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { FollowedValues } from './followed-values';
import type { Debugger } from './trace';

type DebuggerPanelProps = { session: Session; debug: Debugger };

/**
 * Records a run of main.lua and steps through it: lines, locals and the plugin's call stack at each step.
 * @param props The session to record and the debugger holding breakpoints and the recording.
 * @returns The panel.
 */
export function DebuggerPanel(props: DebuggerPanelProps) {
	const count = () => props.debug.count;
	const current = () => props.debug.current;
	const label = () => {
		if (props.debug.recording) {
			return 'Stop recording';
		}

		return count() > 0 ? 'Record again' : 'Record';
	};

	return (
		<div class='debugger-panel'>
			<FollowedValues control={props.session.control} />
			<div class='debugger-controls'>
				<Button
					variant='primary'
					size='sm'
					onClick={() =>
						void (props.debug.recording
							? props.debug.stop(props.session)
							: props.debug.record(props.session))
					}
				>
					{label()}
				</Button>
				<Show when={count() > 0 && !props.debug.recording}>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => props.debug.reverseContinue()}
					>
						Back to last stop
					</Button>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => props.debug.stepOverBack()}
					>
						Step over back
					</Button>
					<Button variant='secondary' size='sm' onClick={() => props.debug.stepBack()}>
						Step back
					</Button>
					<Button variant='secondary' size='sm' onClick={() => props.debug.stepOver()}>
						Step over
					</Button>
					<Button variant='secondary' size='sm' onClick={() => props.debug.stepForward()}>
						Step into
					</Button>
					<Button variant='secondary' size='sm' onClick={() => props.debug.continue()}>
						Continue
					</Button>
					<span class='console-muted'>
						step {props.debug.index + 1} of {count()}
					</span>
				</Show>
			</div>
			<Show when={!props.debug.recording && props.debug.started.length > 0}>
				<div class='debugger-controls' role='group' aria-label='Stop where these start'>
					<span class='console-muted'>Stop where these start:</span>
					<For each={props.debug.started}>
						{(part) => (
							<button
								type='button'
								class='debugger-stop'
								aria-pressed={
									props.debug.stopsAtStart(part.name) ? 'true' : 'false'
								}
								onClick={() => props.debug.toggleStart(part.name)}
							>
								{part.name.replaceAll('_', ' ')}{' '}
								<span class='console-muted'>{part.times}×</span>
							</button>
						)}
					</For>
				</div>
			</Show>
			<Show when={props.debug.recording}>
				<p class='console-muted'>
					The addon started over and every line it runs is kept. Use the phone, then stop.
				</p>
			</Show>
			<Show when={props.debug.stale(props.session.source)}>
				<p class='console-muted'>The code changed since this recording; record again.</p>
			</Show>
			<Show when={props.debug.error}>
				{(error) => <pre class='console-pre tests-error'>{error()}</pre>}
			</Show>
			<Show
				when={!props.debug.recording && current()}
				fallback={
					<Show when={!props.debug.recording}>
						<p class='console-muted'>
							Click the margin left of a line number to set a breakpoint, then record.
							Each line main.lua runs on the phone is kept, so you can step forwards
							and back.
						</p>
					</Show>
				}
			>
				{(step) => (
					<div class='debugger-state'>
						<section>
							<h4>Running</h4>
							<code>{props.debug.runningAt(step())}</code>
						</section>
						<section>
							<h4>Locals at line {step().line}</h4>
							<For each={step().locals}>
								{(local) => (
									<button
										type='button'
										class='console-row'
										aria-label={`Go back to the line that set ${local.name}`}
										onClick={() => props.debug.lastChange(local.name)}
									>
										<code>{local.name}</code>
										<code class='console-muted'>{local.value}</code>
									</button>
								)}
							</For>
						</section>
						<section>
							<h4>Storage and settings</h4>
							<For
								each={props.debug.storageAt(step())}
								fallback={<p class='console-muted'>nothing stored yet</p>}
							>
								{(entry) => (
									<div class='console-row' data-changed={entry.changed}>
										<code>{entry.key}</code>
										<code class='console-muted'>{entry.value}</code>
										<button
											type='button'
											class='debugger-stop'
											aria-pressed={
												props.debug.stopsAtChange(entry) ? 'true' : 'false'
											}
											aria-label={`Stop when ${entry.key} changes`}
											onClick={() => props.debug.toggleChange(entry)}
										>
											Stop when it changes
										</button>
									</div>
								)}
							</For>
						</section>
						<section>
							<h4>Call stack</h4>
							<For each={step().stack}>
								{(frame) => (
									<div class='console-row'>
										<code>{frame.name}</code>
										<span class='console-muted'>line {frame.line}</span>
									</div>
								)}
							</For>
						</section>
					</div>
				)}
			</Show>
		</div>
	);
}
