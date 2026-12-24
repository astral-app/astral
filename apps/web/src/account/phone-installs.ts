import type { Addon } from '~/addons/catalog';
import type { Failure } from '~/studio/engine/rust/service-api.gen';

import { API } from './session';

export type Sending = 'sent' | 'signed-out' | { failed: string };

/**
 * Asks the service to offer an addon on the account's phones.
 * @param addon The addon.
 * @param token The account session.
 * @returns How it went.
 */
export async function sendToPhone(
	addon: Pick<Addon, 'id' | 'kind'>,
	token: string,
): Promise<Sending> {
	const response = await fetch(`${API}/v1/account/installs`, {
		method: 'POST',
		headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
		body: JSON.stringify({ kind: addon.kind, id: addon.id }),
	});

	if (response.status === 401) {
		return 'signed-out';
	}

	if (response.ok) {
		return 'sent';
	}

	const failure = (await response.json().catch(() => ({}))) as Partial<Failure>;

	return { failed: failure.message ?? `astral answered ${response.status}.` };
}
