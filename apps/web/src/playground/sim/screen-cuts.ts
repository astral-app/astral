/** A captured screen and the batch it is drawn through. */
export type RealCut = { name: string; cut: number };

/** The phone routes drawn from captured screens, each with its capture and batch. */
export const REAL_CUTS: Record<string, RealCut> = {
	chat: { name: 'flow', cut: 10 },
	home: { name: 'flow', cut: 14 },
	settings: { name: 'settings', cut: 20 },
	profile: { name: 'session', cut: 36 },
	members: { name: 'session', cut: 43 },
	menu: { name: 'tour', cut: 10 },
	emoji: { name: 'tour', cut: 17 },
	search: { name: 'tour', cut: 29 },
	servers: { name: 'tour', cut: 33 },
	dms: { name: 'tour', cut: 38 },
	notifications: { name: 'tour', cut: 41 },
	you: { name: 'tour', cut: 49 },
	voice: { name: 'voice', cut: 19 },
};
