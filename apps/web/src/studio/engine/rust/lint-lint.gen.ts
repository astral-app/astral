export type Problem = { line: number; severity: Severity; message: string };

export type Severity = 'error' | 'warning' | 'info';
