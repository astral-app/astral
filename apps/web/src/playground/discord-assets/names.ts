import listing from './names.toml';

export type DiscordAssetKind = 'lottie' | 'rive' | 'svg';

export const DISCORD_ASSETS = listing as Record<DiscordAssetKind, string[]>;
