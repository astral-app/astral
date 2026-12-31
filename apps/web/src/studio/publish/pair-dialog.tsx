import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { Show, createSignal, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';

import { inForm, linkForm } from '~/addons/astral-link';
import { qrSvg } from '~/studio/engine/tools';
import { Button } from '~/ui';

import { LiveContainerChoice } from './live-container-choice';

const BRIDGE = 'http://127.0.0.1:9325';
const POLL_MS = 2000;

type Pairing = { link: string; connected: boolean };

type PairDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
};

type Direct =
	| { state: 'idle' }
	| { state: 'waiting'; code: string }
	| { state: 'failed'; message: string };

function studioLink(code: string): string {
	return `astral://dev/pair?studio=${code}`;
}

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
 * Pairs a phone with the studio: straight over WebRTC through a code, or over Wi-Fi from `whizzler astral dev bridge --wireless`.
 * @param props Whether it's open, and how to close it.
 * @returns The dialog.
 */
export function PairDialog(props: PairDialogProps) {
	const [pairing, setPairing] = createSignal<Pairing | string>('');
	const [direct, setDirect] = createSignal<Direct>({ state: 'idle' });

	async function pairDirect() {
		try {
			await props.session.pairDirect((code) => setDirect({ state: 'waiting', code }));
			setDirect({ state: 'idle' });
		} catch (error) {
			setDirect({ state: 'failed', message: (error as Error).message });
		}
	}

	function waitingCode() {
		const current = direct();

		return current.state === 'waiting' ? current.code : undefined;
	}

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
					when={waitingCode()}
					fallback={
						<Show
							when={props.session.phoneDirect}
							fallback={
								<div class='ws-dialog-actions'>
									<Button
										variant='primary'
										size='sm'
										onClick={() => void pairDirect()}
									>
										Pair over the internet
									</Button>
									<span class='ws-note'>
										{direct().state === 'failed'
											? (direct() as { message: string }).message
											: 'No computer bridge needed.'}
									</span>
								</div>
							}
						>
							<p class='ws-note'>The phone is paired over WebRTC.</p>
						</Show>
					}
				>
					{(code) => (
						<>
							<DialogDescription class='ws-dialog-message'>
								Turn on Developer mode in astral's settings, then scan this with the
								phone's camera. The phone connects to this page directly.
							</DialogDescription>
							<div
								class='pair-code'
								innerHTML={qrSvg(inForm(studioLink(code()), linkForm()))}
							/>
							<LiveContainerChoice />
							<p class='ws-note'>Waiting for the phone with code {code()}…</p>
						</>
					)}
				</Show>
				<Show
					when={shown()}
					fallback={
						<DialogDescription class='ws-dialog-message'>
							{pairing() ||
								'Run whizzler astral dev bridge --wireless on this computer, with the phone on the same Wi-Fi.'}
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
							<div
								class='pair-code'
								innerHTML={qrSvg(inForm(current().link, linkForm()))}
							/>
							<LiveContainerChoice />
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
