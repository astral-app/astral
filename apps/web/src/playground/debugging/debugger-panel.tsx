import { For, Show } from 'solid-js';

import { describeInteraction } from '~/playground/sim/timeline';
import type { Session } from '~/playground/session';
import { Button } from '~/ui';

import type { Debugger } from './trace';

type DebuggerPanelProps = { session: Session; debug: Debugger };

function runningLabel(session: Session, step: number): string {
	const happened = session.happened[step - 1];

	return happened ? describeInteraction(happened.interaction) : 'main.lua loading';
}

/**
 * Records a run of main.lua and steps through it: lines, locals and the plugin's call stack at each step.
 * @param props The session to record and the debugger holding breakpoints and the recording.
 * @returns The panel.
 */
export function DebuggerPanel(props: DebuggerPanelProps) {
	const steps = () => props.debug.steps;
	const current = () => props.debug.current;

	return (
		<div class='debugger-panel'>
			<div class='debugger-controls'>
				<Button
					variant='primary'
					size='sm'
					onClick={() => props.debug.record(props.session)}
				>
					{steps().length > 0 ? 'Record again' : 'Record run'}
				</Button>
				<Show when={steps().length > 0}>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => props.debug.reverseContinue()}
					>
						Back to breakpoint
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
						step {props.debug.index + 1} of {steps().length}
					</span>
				</Show>
			</div>
			<Show when={props.debug.stale(props.session.source)}>
				<p class='console-muted'>The code changed since this recording; record again.</p>
			</Show>
			<Show when={props.debug.error}>
				{(error) => <pre class='console-pre tests-error'>{error()}</pre>}
			</Show>
			<Show
				when={current()}
				fallback={
					<p class='console-muted'>
						Click the margin left of a line number to set a breakpoint, then record a
						run. Each line main.lua ran is kept, so you can step forwards and back.
					</p>
				}
			>
				{(step) => (
					<div class='debugger-state'>
						<section>
							<h4>Running</h4>
							<code>{runningLabel(props.session, step().step ?? 0)}</code>
						</section>
						<section>
							<h4>Locals at line {step().line}</h4>
							<For each={step().locals}>
								{(local) => (
									<div class='console-row'>
										<code>{local.name}</code>
										<code class='console-muted'>{local.value}</code>
									</div>
								)}
							</For>
						</section>
						<section>
							<h4>Storage</h4>
							<For
								each={props.debug.storageAt(step())}
								fallback={<p class='console-muted'>nothing stored yet</p>}
							>
								{(entry) => (
									<div class='console-row' data-changed={entry.changed}>
										<code>{entry.key}</code>
										<code class='console-muted'>{entry.value}</code>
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
