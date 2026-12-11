import type { JsonObject } from '~/server/sync';

export type GatewayDispatch = { after: number; type: string; data: JsonObject };

const CHANNEL_ID = '1100000000000000000';
const GUILD_ID = '1200000000000000000';
const NELLY = '1000000000000000002';
const CLYDE = '1000000000000000003';
const PHIBI = '1000000000000000004';
const NEW_MESSAGE = '1300000000000000006';

export const SAMPLE_GATEWAY: GatewayDispatch[] = [
	{
		after: 0,
		type: 'TYPING_START',
		data: { channel_id: CHANNEL_ID, guild_id: GUILD_ID, user_id: NELLY, timestamp: 1767268800 },
	},
	{
		after: 900,
		type: 'MESSAGE_CREATE',
		data: {
			id: NEW_MESSAGE,
			channel_id: CHANNEL_ID,
			guild_id: GUILD_ID,
			author: { id: NELLY, username: 'nelly', global_name: 'Nelly' },
			content: 'hi everyone, the gateway stream is live',
			type: 0,
			timestamp: '2026-01-01T12:06:00Z',
			attachments: [],
			embeds: [],
			mentions: [],
		},
	},
	{
		after: 1800,
		type: 'MESSAGE_REACTION_ADD',
		data: {
			channel_id: CHANNEL_ID,
			guild_id: GUILD_ID,
			message_id: NEW_MESSAGE,
			user_id: PHIBI,
			emoji: { id: null, name: '👍' },
		},
	},
	{
		after: 2700,
		type: 'MESSAGE_UPDATE',
		data: {
			id: NEW_MESSAGE,
			channel_id: CHANNEL_ID,
			guild_id: GUILD_ID,
			content: 'hi everyone, the gateway stream is live (edited)',
			edited_timestamp: '2026-01-01T12:07:00Z',
		},
	},
	{
		after: 3600,
		type: 'PRESENCE_UPDATE',
		data: { user: { id: CLYDE }, guild_id: GUILD_ID, status: 'online', activities: [] },
	},
	{
		after: 4500,
		type: 'MESSAGE_DELETE',
		data: { id: '1300000000000000002', channel_id: CHANNEL_ID, guild_id: GUILD_ID },
	},
];
