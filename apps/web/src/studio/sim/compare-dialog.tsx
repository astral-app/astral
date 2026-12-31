import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';
import { type ScreenComparison, compareScreens, differenceCount } from './screen-compare';

/**
 * Compares the screen the paired phone shows with the simulated one and lists what differs.
 * @param props The session, and whether the dialog is open.
 * @returns The dialog.
 */
export function CompareDialog(props: {
	session: Session;
	open: boolean;
	onOpenChange: (open: boolean) => void;
}) {
	const [comparison, setComparison] = createSignal<ScreenComparison>();
	const [problem, setProblem] = createSignal<string>();
	const [comparing, setComparing] = createSignal(false);

	async function compare() {
		setComparing(true);
		setProblem(undefined);

		try {
			const [phone, simulated] = await Promise.all([
				props.session.deviceTree(),
				props.session.control.phone.dev('POST', '/screen'),
			]);
			setComparison(compareScreens(phone, simulated.body));
		} catch (error) {
			setComparison(undefined);
			setProblem(
				`No paired phone answered: ${error instanceof Error ? error.message : String(error)}. Pair one with whizzler astral dev, or open the studio from the phone's developer settings.`,
			);
		} finally {
			setComparing(false);
		}
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog compare-dialog'>
				<DialogTitle class='ws-dialog-title'>Compare with the phone</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					Open the same screen on the paired phone and in the simulator, then compare what
					each shows by accessibility id and text.
				</DialogDescription>
				<Button
					variant='secondary'
					size='sm'
					disabled={comparing()}
					onClick={() => void compare()}
				>
					{comparing() ? 'Comparing…' : 'Compare screens'}
				</Button>
				<Show when={problem()}>
					{(message) => <p class='console-muted'>{message()}</p>}
				</Show>
				<Show when={comparison()}>
					{(found) => (
						<div class='compare-results'>
							<p class='console-muted'>
								{differenceCount(found()) === 0
									? 'The screens show the same ids and text.'
									: `${differenceCount(found())} differences`}
							</p>
							<Show when={found().changedText.length > 0}>
								<h4>Different text</h4>
								<ul>
									<For each={found().changedText}>
										{(change) => (
											<li>
												<code>{change.identifier}</code> phone “
												{change.phone}”, simulator “{change.simulated}”
											</li>
										)}
									</For>
								</ul>
							</Show>
							<Show when={found().onlyOnPhone.length > 0}>
								<h4>Only on the phone</h4>
								<ul>
									<For each={found().onlyOnPhone}>
										{(seen) => (
											<li>
												<code>{seen.identifier}</code> {seen.text}
											</li>
										)}
									</For>
								</ul>
							</Show>
							<Show when={found().onlyInSimulator.length > 0}>
								<h4>Only in the simulator</h4>
								<ul>
									<For each={found().onlyInSimulator}>
										{(seen) => (
											<li>
												<code>{seen.identifier}</code> {seen.text}
											</li>
										)}
									</For>
								</ul>
							</Show>
							<Show
								when={
									found().textOnlyOnPhone.length +
										found().textOnlyInSimulator.length >
									0
								}
							>
								<h4>Text only one side shows</h4>
								<ul>
									<For each={found().textOnlyOnPhone}>
										{(text) => <li>Phone: {text}</li>}
									</For>
									<For each={found().textOnlyInSimulator}>
										{(text) => <li>Simulator: {text}</li>}
									</For>
								</ul>
							</Show>
						</div>
					)}
				</Show>
			</DialogContent>
		</Dialog>
	);
}
