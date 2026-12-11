import listing from './locales.toml';

export const DISCORD_LOCALES = listing.locales as readonly string[];

export type DiscordLocale = string;
