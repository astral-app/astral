import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { Show } from 'solid-js';

import { qrSvg } from '~/studio/engine/tools';

type PhoneLinkDialogProps = {
	link: string | undefined;
	onOpenChange: (open: boolean) => void;
};

const LOOPBACK_HOSTS = new Set(['localhost', '127.0.0.1', '[::1]']);

function isLoopback(link: string): boolean {
	return LOOPBACK_HOSTS.has(new URL(link).hostname);
}

/**
 * Shows a QR code that opens the open addon in a phone's browser, in the simulator alone, to try it under a real finger.
 * @param props The link, undefined while closed, and how to close it.
 * @returns The dialog.
 */
export function PhoneLinkDialog(props: PhoneLinkDialogProps) {
	return (
		<Dialog open={props.link !== undefined} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog pair-dialog'>
				<DialogTitle class='ws-dialog-title'>Open on a phone</DialogTitle>
				<Show when={props.link}>
					{(link) => (
						<>
							<DialogDescription class='ws-dialog-message'>
								Scan this with a phone's camera to run the addon in the simulator in
								its browser. The link carries the code, so the phone shows it as it
								is now.
							</DialogDescription>
							<div class='pair-code' innerHTML={qrSvg(link())} />
							<Show when={isLoopback(link())}>
								<p class='ws-note'>
									This studio runs on this computer only, so a phone can't open
									the link. Open the studio from an address the phone can reach.
								</p>
							</Show>
						</>
					)}
				</Show>
			</DialogContent>
		</Dialog>
	);
}
