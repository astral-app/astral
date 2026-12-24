export type Problem = { line: number; column?: number; length?: number; severity: Severity; message: string };

export type Severity = 'error' | 'warning' | 'info';
