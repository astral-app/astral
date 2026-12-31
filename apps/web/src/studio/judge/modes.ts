import type { HiddenMode } from '~/studio/engine/rust/phone-judge-modes.gen';
import type { Sent } from '~/studio/engine/rust/phone-judge-stage.gen';
import type { Session } from '~/studio/session';

import { tryOut } from './trials';
import type { Check, Judged, Verdict } from './verdict';

const ACTIONS: Record<HiddenMode['action'], string> = {
	type: 'typing',
	send: 'sending a message',
	reply: 'replying',
	edit: 'editing a message',
};
const LONGEST_REQUEST = 160;

function told(sent: Sent[]): string {
	if (sent.length === 0) {
		return 'nothing';
	}

	const text = sent
		.map(({ method, address, body }) =>
			body === null ? `${method} ${address}` : `${method} ${address} ${JSON.stringify(body)}`,
		)
		.join(', ');

	return text.length > LONGEST_REQUEST ? `${text.slice(0, LONGEST_REQUEST)}…` : text;
}

function lineNaming(source: string, key: string): number | undefined {
	const index = source.split('\n').findIndex((line) => line.includes(`"${key}"`));

	return index === -1 ? undefined : index + 1;
}

function marker(key: string, value: unknown): string {
	const wanted = JSON.stringify(value);

	return `
astral.ui.composer_button("${key}_marker", {
	label = "${key}",
	icon = "res://ic_mana_eye_slash",
	visible = || -> astral.settings.get("${key}") == ${wanted},
}, fn()
	astral.ui.toast("${key} is on")
end)

astral.settings.on_change("${key}", fn()
	astral.ui.refresh()
end)
`;
}

/**
 * Says which settings change what is sent without a sign on the screen.
 * @param found The settings.
 * @param source The addon's main.lua.
 * @returns A finding for each setting.
 */
export function modeVerdicts(found: HiddenMode[], source: string): Verdict[] {
	return found.map(({ key, value, with: other, action, sent_usually, sent }) => {
		const setting = `${key} is ${JSON.stringify(value)}`;
		const hidden = other ? ` while ${other[0]} is ${JSON.stringify(other[1])}` : '';

		return {
			about: `${key} ${other?.[0] ?? ''}`.trim(),
			title: `Nobody can see that ${setting}${hidden}`,
			detail: `The chat looks the same, but ${ACTIONS[action]} sent ${told(sent)} instead of ${told(sent_usually)}.`,
			soft: other !== null,
			line: lineNaming(source, key),
			remedies: [
				{
					label: 'Show it beside the message field',
					source: `${source.trimEnd()}\n${marker(key, value)}`,
				},
			],
		};
	});
}

async function run(session: Session): Promise<Judged> {
	const { settings, found } = await tryOut(session, { kind: 'modes' });

	return {
		verdicts: modeVerdicts(found, session.source),
		summary: `${settings} ${settings === 1 ? 'setting was' : 'settings were'} tried while typing, sending, replying and editing.`,
	};
}

/** Finds settings that change what is sent although the chat looks the same. */
export const modeCheck: Check = {
	id: 'modes',
	name: 'Settings nobody can see',
	about: 'Types, sends, replies and edits once for every value of every setting, and compares what was sent with what the screen showed.',
	busy: 'Comparing…',
	run,
};
