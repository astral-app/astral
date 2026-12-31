import type { Session } from '~/studio/session';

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
};

export type Judged = { verdicts: Verdict[]; summary: string };

/** A check that judges the running addon the way a person would. */
export type Check = {
	id: string;
	name: string;
	about: string;
	/** What the button says while it runs. */
	busy: string;
	/** Whether it runs again after every change to the source, once it ran. */
	follows?: boolean;
	run: (session: Session) => Promise<Judged>;
};
