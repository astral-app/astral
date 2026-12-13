import { For, Show, createMemo } from 'solid-js';

import { outline, type OutlineSymbol } from '~/playground/engine/tools';

const KIND_LABELS: Record<number, string> = { 6: 'method', 12: 'function', 13: 'local' };

type Row = { symbol: OutlineSymbol; depth: number };

function rows(symbols: OutlineSymbol[], depth = 0): Row[] {
	return symbols.flatMap((symbol) => [{ symbol, depth }, ...rows(symbol.children, depth + 1)]);
}

function safeOutline(source: string): OutlineSymbol[] {
	try {
		return outline(source);
	} catch {
		return [];
	}
}

type OutlineProps = { source: string; reveal: (line: number) => void };

/**
 * The functions, module fields and locals of the open file, as the language server outlines them.
 * @param props The source and a callback that scrolls the editor to a line.
 * @returns The outline list.
 */
export function Outline(props: OutlineProps) {
	const items = createMemo(() => rows(safeOutline(props.source)));

	return (
		<nav class='pg-outline' aria-label='Outline'>
			<h3 class='pg-outline-title'>Outline</h3>
			<Show
				when={items().length > 0}
				fallback={<p class='pg-outline-empty'>No symbols yet</p>}
			>
				<ul>
					<For each={items()}>
						{(row) => (
							<li style={{ '--depth': row.depth }}>
								<button
									type='button'
									title={`Line ${row.symbol.selectionRange.start.line + 1}`}
									onClick={() =>
										props.reveal(row.symbol.selectionRange.start.line + 1)
									}
								>
									<span class='pg-outline-kind'>
										{KIND_LABELS[row.symbol.kind] ?? 'symbol'}
									</span>
									<span class='pg-outline-name'>{row.symbol.name}</span>
								</button>
							</li>
						)}
					</For>
				</ul>
			</Show>
		</nav>
	);
}
