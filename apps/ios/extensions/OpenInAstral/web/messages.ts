export type LoginSession = {
	state: string;
	createdAt: number;
	returning: boolean;
};

export type PageAction = {
	open: string | null;
	redirect: boolean;
	banner: boolean;
};

export type LoginStatus = {
	message: string;
	returns: boolean;
};

export type LogicRequest =
	| { op: 'links'; urls: string[] }
	| { op: 'page'; url: string; signing_in: boolean }
	| { op: 'discord_page'; url: string }
	| { op: 'capture_login'; hash: string; now: number }
	| { op: 'restore_login'; stored: string; now: number }
	| { op: 'login_remaining'; created_at: number; now: number }
	| { op: 'handoff'; token: string; key: string }
	| { op: 'login_status'; event: string }
	| { op: 'popup_change'; id: string; value: boolean; show_banner: boolean; instant_open: boolean };

export type LogicMessage = { logic: LogicRequest };

export async function ask<T>(request: LogicRequest): Promise<T> {
	return (await browser.runtime.sendMessage({ logic: request } satisfies LogicMessage)) as T;
}
