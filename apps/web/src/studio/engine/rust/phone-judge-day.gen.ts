export type Day = { done: boolean; hours: number; messages: number; interruptions: Array<Interruption> };

export type Interruption = { at_ms: number; way: Way; line: string | null; person: string | null };

export type Way = 'toast' | 'buzz' | 'sound' | 'notification' | 'spoken';
