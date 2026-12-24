import { type Sending, sendToPhone } from '~/account/phone-installs';
import { readSession, signInUrl, takeFragmentSession, writeSession } from '~/account/session';
import { toast } from '~/ui';

import type { Addon } from './catalog';

const SEND_AFTER_SIGN_IN = 'astral.send-after-sign-in';

/** Signs in first, and remembers in this tab which addon to send on return. */
function signInToSend(addon: Addon) {
	sessionStorage.setItem(SEND_AFTER_SIGN_IN, addon.id);
	location.assign(signInUrl());
}

/**
 * Sends an addon to the account's phones, signing in first when needed.
 * @param addon The addon.
 */
export async function send(addon: Addon) {
	const token = readSession();

	if (!token) {
		signInToSend(addon);
		return;
	}

	const sending = await sendToPhone(addon, token).catch((): Sending => ({
		failed: "Couldn't reach astral. Check your connection.",
	}));

	if (sending === 'signed-out') {
		writeSession(null);
		signInToSend(addon);
	} else if (sending === 'sent') {
		toast.success('Sent. Open Discord on your phone to install it.');
	} else {
		toast.error(sending.failed);
	}
}

/**
 * Finishes a send that had to sign in first. Only a click in this tab starts one, never a link.
 * @param addon The addon whose page is open.
 */
export function resumeSend(addon: Addon) {
	const fresh = takeFragmentSession();
	const wanted = sessionStorage.getItem(SEND_AFTER_SIGN_IN);

	sessionStorage.removeItem(SEND_AFTER_SIGN_IN);

	if (!fresh) {
		return;
	}

	writeSession(fresh);

	if (wanted === addon.id) {
		void send(addon);
	}
}
