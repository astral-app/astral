const AVATAR_COUNT = 8;

/**
 * Discord's default avatar for a user without one, picked from the user id.
 * @param id The user id.
 * @returns The image URL.
 */
export function defaultAvatar(id: string): string {
	const index = /^\d+$/.test(id) ? Number((BigInt(id) >> 22n) % BigInt(AVATAR_COUNT)) : 0;

	return `/discord-avatars/${index}.png`;
}
