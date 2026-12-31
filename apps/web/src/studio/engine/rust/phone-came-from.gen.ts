export type Beside = { note: number; text: string; source: Source };

export type Done = { kind: 'shown'; addon: string; way: string; offset: number | null } | { kind: 'joined' } | { kind: 'called'; name: string; field: string | null } | { kind: 'kept'; place: Source };

export type Line = { chunk: string; line: number };

export type Link = { line: Line | null; text: string; word: string; times: number; sure: boolean; beside: Array<Beside> } & Done;

export type Question = { asked: 'shown'; node: number; text: string; before: string; word: string } | { asked: 'note'; note: number; word: string };

export type Source = { source: 'event'; name: string; field: string | null; moment: number | null } | { source: 'setting'; key: string } | { source: 'storage'; key: string } | { source: 'file'; name: string } | { source: 'web'; address: string; field: string | null; moment: number | null } | { source: 'handed'; to: string; field: string | null; moment: number | null } | { source: 'answer'; call: string; field: string | null } | { source: 'number' } | { source: 'bytes' } | { source: 'code' } | { source: 'discord' } | { source: 'forgotten' };

export type Trail = { links: Array<Link>; source: Source; line: Line | null; text: string; word: string };
