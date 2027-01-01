export type Block = { track: Track; kind: string; label: string; at: number; seconds: number; placed: boolean };

export type Edit = { kind: 'move'; block: number; at: number; later: boolean } | { kind: 'stretch'; block: number; seconds: number } | { kind: 'copy'; block: number; at: number } | { kind: 'remove'; block: number };

export type Timeline = { name: string; blocks: Array<Block> };

export type Track = 'taps' | 'people' | 'network' | 'time';
