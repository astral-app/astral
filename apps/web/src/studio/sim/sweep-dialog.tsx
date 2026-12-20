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
import { discordLocale, setDiscordLocale } from '~/studio/discord-strings/strings';
import { screenDirection, setRightToLeft } from './direction';
import { phoneSnapshot } from './phone-canvas';
import { sweepCases, type SweepCase } from './sweep';
import { setTextScale, textScale } from './text-scale';

type Shot = { label: string; picture: string | null };

const SHOT_WIDTH = 220;
const SETTLE_MS = 700;

function settled(): Promise<void> {
	return new Promise((resolve) =>
		setTimeout(
			() => requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
			SETTLE_MS,
		),
	);
}

async function apply(session: Session, sweepCase: SweepCase) {
	session.locale = sweepCase.locale;
	await setDiscordLocale(sweepCase.locale);
	setRightToLeft(sweepCase.rightToLeft);
	setTextScale(sweepCase.scale);
	await settled();
}

/**
 * Shows the phone's screen in long and tall languages, right to left and at large text sizes, one picture each.
 * @param props The session, and whether the dialog is open.
 * @returns The dialog.
 */
export function SweepDialog(props: {
	session: Session;
	open: boolean;
	onOpenChange: (open: boolean) => void;
}) {
	const [shots, setShots] = createSignal<Shot[]>([]);
	const [sweeping, setSweeping] = createSignal(false);

	async function sweep() {
		const before = {
			locale: discordLocale(),
			rightToLeft: screenDirection() === 'rtl',
			scale: textScale(),
		};
		setSweeping(true);
		setShots([]);

		try {
			for (const sweepCase of sweepCases()) {
				await apply(props.session, sweepCase);
				setShots((taken) => [
					...taken,
					{ label: sweepCase.label, picture: phoneSnapshot(SHOT_WIDTH) },
				]);
			}
		} finally {
			await apply(props.session, { ...before, label: '' });
			setSweeping(false);
		}
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog matrix-dialog'>
				<DialogTitle class='ws-dialog-title'>Sweep</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					The screen that is open now in long and tall languages, right to left and at the
					largest text sizes, to spot text that is cut off or overlaps.
				</DialogDescription>
				<Button
					variant='secondary'
					size='sm'
					disabled={sweeping()}
					onClick={() => void sweep()}
				>
					{sweeping() ? 'Sweeping…' : 'Sweep this screen'}
				</Button>
				<div class='matrix-grid'>
					<For each={shots()}>
						{(shot) => (
							<figure class='matrix-cell'>
								<Show when={shot.picture} fallback={<span>No phone showing</span>}>
									{(picture) => (
										<img src={picture()} width={SHOT_WIDTH} alt={shot.label} />
									)}
								</Show>
								<figcaption>{shot.label}</figcaption>
							</figure>
						)}
					</For>
				</div>
			</DialogContent>
		</Dialog>
	);
}
