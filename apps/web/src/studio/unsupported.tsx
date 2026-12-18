import { Show } from 'solid-js';

import type { Session } from './session';

const SHOWN = 3;

function listed(names: string[]): string {
	const rest = names.length - SHOWN;

	return rest > 0 ? `${names.slice(0, SHOWN).join(', ')} and ${rest} more` : names.join(', ');
}

/**
 * Lists the permissions the addon declares but has not used yet, so its manifest can ask for less.
 * @param props The session.
 * @returns The mark, or nothing while every declared permission was used.
 */
export function UnusedPermissions(props: { session: Session }) {
	return (
		<Show when={props.session.control.unusedPermissions.length > 0}>
			<div class='device-unsupported device-unused-permissions' role='status'>
				<span title={props.session.control.unusedPermissions.join('\n')}>
					<b>Unused so far</b> {listed(props.session.control.unusedPermissions)}
				</span>
			</div>
		</Show>
	);
}

/**
 * Says what the addon used that the simulated phone cannot answer for, with the way to a real one.
 * @param props The session, and how to send the addon to a connected phone.
 * @returns The mark, or nothing while the phone answers for everything.
 */
export function Unsupported(props: { session: Session; tryOnPhone: () => void }) {
	return (
		<Show when={props.session.control.unsupported.length > 0}>
			<div class='device-unsupported' role='status'>
				<span title={props.session.control.unsupported.join('\n')}>
					<b>Not simulated</b> {listed(props.session.control.unsupported)}
				</span>
				<button type='button' class='pg-input' onClick={() => props.tryOnPhone()}>
					Try on a phone
				</button>
			</div>
		</Show>
	);
}
