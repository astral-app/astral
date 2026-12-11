import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { Show, createSignal, onSettled } from 'solid-js';

import { qrSvg } from '~/playground/engine/tools';

const BRIDGE = 'http://127.0.0.1:9325';
const POLL_MS = 2000;

type Pairing = { link: string; connected: boolean };

type PairDialogProps = { open: boolean; onOpenChange: (open: boolean) => void };

async function readPairing(): Promise<Pairing | string> {
	try {
		const response = await fetch(`${BRIDGE}/pairing`);
		const reply = (await response.json()) as Partial<Pairing> & { error?: string };

		return reply.link
			? { link: reply.link, connected: Boolean(reply.connected) }
			: (reply.error ?? '');
	} catch {
		return '';
	}
}

/**
 * Shows the QR code a phone scans to take the studio's pushes over Wi-Fi, from `cargo astral dev bridge --wireless`.
 * @param props Whether it's open, and how to close it.
 * @returns The dialog.
 */
export function PairDialog(props: PairDialogProps) {
	const [pairing, setPairing] = createSignal<Pairing | string>('');

	onSettled(() => {
		const timer = setInterval(() => {
			if (props.open) {
				void readPairing().then(setPairing);
			}
		}, POLL_MS);

		return () => clearInterval(timer);
	});

	function shown() {
		const current = pairing();

		return typeof current === 'string' ? undefined : current;
	}

	return (
		<Dialog
			open={props.open}
			onOpenChange={(open) => {
				if (open) {
					void readPairing().then(setPairing);
				}

				props.onOpenChange(open);
			}}
		>
			<DialogBackdrop />
			<DialogContent class='ws-dialog pair-dialog'>
				<DialogTitle class='ws-dialog-title'>Pair a phone</DialogTitle>
				<Show
					when={shown()}
					fallback={
						<DialogDescription class='ws-dialog-message'>
							{pairing() ||
								'Run cargo astral dev bridge --wireless on this computer, with the phone on the same Wi-Fi.'}
						</DialogDescription>
					}
				>
					{(current) => (
						<>
							<DialogDescription class='ws-dialog-message'>
								Turn on Developer mode in astral's settings, then scan this with the
								phone's camera. Push to device then installs on the phone over
								Wi-Fi.
							</DialogDescription>
							<div class='pair-code' innerHTML={qrSvg(current().link)} />
							<p class='ws-note'>
								{current().connected
									? 'The phone is connected.'
									: 'Waiting for the phone…'}
							</p>
						</>
					)}
				</Show>
			</DialogContent>
		</Dialog>
	);
}
