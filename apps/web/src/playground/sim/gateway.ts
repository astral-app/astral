import type { JsonObject } from '~/server/sync';

export type GatewayDispatch = { after: number; type: string; data: JsonObject };

export type GatewayPlace = {
	me: string;
	server: string;
	channel: string;
	people: { id: string; name: string; bot: boolean }[];
};

const DISCORD_EPOCH = 1_420_070_400_000n;
const TIMESTAMP_SHIFT = 22n;
const TEXT = 'hi everyone, the gateway stream is live';

function idAt(milliseconds: number): string {
	return String((BigInt(milliseconds) - DISCORD_EPOCH) << TIMESTAMP_SHIFT);
}

/**
 * Writes a few seconds of gateway events: someone types, sends, gets a reaction, edits and deletes.
 * @param place Where the phone is and who is there.
 * @returns The events with their delays.
 */
export function sampleGateway({ me, server, channel, people }: GatewayPlace): GatewayDispatch[] {
	const others = people.filter((person) => person.id !== me && !person.bot);
	const author = others[0] ?? { id: me, name: 'Someone' };
	const friend = others[1] ?? author;
	const now = Date.now();
	const message = idAt(now);
	const place = { channel_id: channel, guild_id: server };

	return [
		{
			after: 0,
			type: 'TYPING_START',
			data: { ...place, user_id: author.id, timestamp: Math.floor(now / 1000) },
		},
		{
			after: 900,
			type: 'MESSAGE_CREATE',
			data: {
				...place,
				id: message,
				author: { id: author.id, username: author.name, global_name: author.name },
				content: TEXT,
				type: 0,
				timestamp: new Date(now).toISOString(),
				attachments: [],
				embeds: [],
				mentions: [],
			},
		},
		{
			after: 1800,
			type: 'MESSAGE_REACTION_ADD',
			data: {
				...place,
				message_id: message,
				user_id: friend.id,
				emoji: { id: null, name: '👍' },
			},
		},
		{
			after: 2700,
			type: 'MESSAGE_UPDATE',
			data: {
				...place,
				id: message,
				content: `${TEXT} (edited)`,
				edited_timestamp: new Date(now).toISOString(),
			},
		},
		{
			after: 3600,
			type: 'PRESENCE_UPDATE',
			data: { user: { id: friend.id }, guild_id: server, status: 'online', activities: [] },
		},
		{ after: 4500, type: 'MESSAGE_DELETE', data: { ...place, id: message } },
	];
}
