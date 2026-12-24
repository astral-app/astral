export type SyncState = { base?: string | null; local: string; remote?: string | null };

export type SyncStep = 'same' | 'pull' | 'push' | 'conflict';
