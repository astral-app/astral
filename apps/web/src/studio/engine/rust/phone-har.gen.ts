export type Exchange = { id: number; method: string; url: string; status: number; error: string | null; took: number; is_text: boolean };

export type KeptAnswer = { method: string; url: string; status: number; body: string };
