export type Argument = { name: string; code: string; shared: string };

export type Call = { arguments: Array<Argument>; state: Record<string, string> };

export type Function = { name: string; which: number; line: number; parameters: Array<string>; takes_more: boolean };

export type Returned = { code: string | null; problem: string | null; is_private: boolean };

export type Target = { chunk: string; name: string; which: number };
