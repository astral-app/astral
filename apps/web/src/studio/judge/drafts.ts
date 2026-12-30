import type { Draft, Interruption } from '~/studio/engine/rust/phone-judge-drafts.gen';
import type { Session } from '~/studio/session';

import { lineOfByte } from './source-place';
import { tryOut } from './trials';
import type { Check, Judged, Verdict } from './verdict';

const NAMES: Record<Interruption, string> = {
	swiped: 'Swiped away',
	away: 'Another app',
	called: 'A call',
	offline: 'No network while sending',
	restarted: 'Discord starts again',
};

const KEEPER = `
local draft = {
	read = || -> astral.storage.get("draft", ""),
	keep = fn(text)
		astral.storage.set("draft", text)
	end,
	sent = || -> astral.storage.remove("draft"),
}
`;

function outcome(kept: boolean | null): string {
	if (kept === null) {
		return 'cannot happen';
	}

	return kept ? 'kept' : 'lost';
}

function withKeeper(source: string): string {
	const lines = source.split('\n');
	const first = lines.findIndex((line) => line.trim() !== '' && !line.startsWith('--'));

	return [...lines.slice(0, first), KEEPER.trim(), '', ...lines.slice(first)].join('\n');
}

/**
 * Says which text fields lose what a person was writing.
 * @param found The fields and what became of a sentence in each.
 * @param source The addon's main.lua.
 * @returns A finding for each field that lost it at least once.
 */
export function draftVerdicts(found: Draft[], source: string): Verdict[] {
	return found
		.filter(({ outcomes }) => outcomes.some(({ kept }) => kept === false))
		.map(({ label, deeds, offset, outcomes }) => {
			const lost = outcomes.filter(({ kept }) => kept === false).length;

			return {
				about: label,
				title: `${label} loses half-written text in ${lost} of ${outcomes.length} cases`,
				detail: 'Give the field a change_action that calls draft.keep, show draft.read() when it opens again, and call draft.sent() only once the answer has come. This needs the storage permission. If closing it means throwing the text away, say that it is meant to be.',
				line: offset === null ? undefined : lineOfByte(source, offset),
				table: outcomes.map(({ interruption, kept }) => ({
					name: NAMES[interruption],
					value: outcome(kept),
				})),
				replay: deeds,
				remedies: source.includes(KEEPER.trim())
					? []
					: [{ label: 'Add a draft keeper', source: withKeeper(source) }],
			};
		});
}

async function run(session: Session): Promise<Judged> {
	const { fields, found } = await tryOut(session, { kind: 'drafts' });

	return {
		verdicts: draftVerdicts(found, session.source),
		summary:
			fields === 0
				? 'The addon shows no text field of its own.'
				: `A sentence was typed into ${fields} ${fields === 1 ? 'field' : 'fields'} and interrupted in five ways.`,
	};
}

/** Finds text fields that lose half-written text when something interrupts. */
export const draftCheck: Check = {
	id: 'drafts',
	name: 'Lost text',
	about: "Types a sentence into each of the addon's text fields, interrupts it in five ways, goes back the same way and looks for the sentence.",
	busy: 'Interrupting…',
	run,
};
