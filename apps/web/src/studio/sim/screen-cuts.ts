/** A captured screen and the batch it is drawn through. */
export type RealCut = { name: string; cut: number };

/** The phone routes drawn from captured screens, each with its capture and batch. */
export const REAL_CUTS: Record<string, RealCut> = {
	chat: { name: 'flow', cut: 10 },
	home: { name: 'flow', cut: 14 },
	settings: { name: 'settings', cut: 20 },
	profile: { name: 'session', cut: 36 },
	members: { name: 'session', cut: 43 },
	menu: { name: 'flow', cut: 12 },
	emoji: { name: 'emoji', cut: 24 },
	search: { name: 'tour', cut: 29 },
	servers: { name: 'tour', cut: 33 },
	dms: { name: 'flow', cut: 19 },
	notifications: { name: 'flow', cut: 25 },
	you: { name: 'flow', cut: 32 },
	voice: { name: 'voice', cut: 19 },
};
