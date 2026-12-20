/** The sounds Discord plays that a sound pack can replace, by the name Discord plays them under. */
export const DISCORD_SOUNDS = [
	{ sound: 'message1', label: 'New message' },
	{ sound: 'mute', label: 'Mute' },
	{ sound: 'unmute', label: 'Unmute' },
	{ sound: 'deafen', label: 'Deafen' },
	{ sound: 'undeafen', label: 'Undeafen' },
	{ sound: 'ptt_start', label: 'Push to talk on' },
	{ sound: 'ptt_stop', label: 'Push to talk off' },
	{ sound: 'user_join', label: 'Someone joins voice' },
	{ sound: 'user_leave', label: 'Someone leaves voice' },
	{ sound: 'user_moved', label: 'Moved to another channel' },
	{ sound: 'disconnect', label: 'Disconnected' },
	{ sound: 'stream_started', label: 'Stream started' },
	{ sound: 'stream_ended', label: 'Stream ended' },
	{ sound: 'call_ringing', label: 'Incoming call' },
] as const;

/**
 * How the site and the studio name a Discord sound.
 * @param sound The name Discord plays it under, such as `message1`.
 * @returns Its label, or the name itself for a sound astral doesn't list.
 */
export function soundLabel(sound: string): string {
	return (
		DISCORD_SOUNDS.find((entry) => entry.sound === sound)?.label ?? sound.replaceAll('_', ' ')
	);
}
