import { Show } from 'solid-js';

import type { Session } from './session';

const SHOWN = 3;

function listed(names: string[]): string {
	const rest = names.length - SHOWN;

	return rest > 0 ? `${names.slice(0, SHOWN).join(', ')} and ${rest} more` : names.join(', ');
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
