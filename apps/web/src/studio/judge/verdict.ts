import type { Interruption } from '~/studio/engine/rust/phone-judge-day.gen';
import type { Session } from '~/studio/session';
import type { Deed } from '~/studio/testing/hunt';

/** One change to the addon that would settle a finding. */
export type Remedy = { label: string; source: string };

/** A text in the colours the addon gave it. */
export type Sample = { text: string; color: string; background?: string };

/** Something about the addon a person would notice. */
export type Verdict = {
	/** What it is about, the same in every run, so it can be accepted. */
	about: string;
	title: string;
	detail?: string;
	/** Only worth knowing, not a mistake. */
	soft?: boolean;
	line?: number;
	/** What to outline on the phone. */
	nodes?: number[];
	remedies?: Remedy[];
	/** Texts to compare by eye, drawn large in their colours. */
	samples?: Sample[];
	/** One result for each thing that was tried. */
	table?: { name: string; value: string }[];
	/** The way to see it happen on the phone. */
	replay?: Deed[];
};

export type Judged = { verdicts: Verdict[]; summary: string; day?: Interruption[] };

/** A number the author can choose before a check runs. */
export type Amount = { label: string; usual: number; least: number; most: number; step: number };

/** A check that judges the running addon the way a person would. */
export type Check = {
	id: string;
	name: string;
	about: string;
	/** What the button says while it runs. */
	busy: string;
	/** Whether it runs again after every change to the source, once it ran. */
	follows?: boolean;
	amount?: Amount;
	run: (session: Session, amount?: number) => Promise<Judged>;
};
