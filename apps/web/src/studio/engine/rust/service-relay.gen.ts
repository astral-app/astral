export type Answered = { status: number; url: string; headers: Record<string, string> };

export type Asked = { url: string; method?: string; headers?: Record<string, string> };
