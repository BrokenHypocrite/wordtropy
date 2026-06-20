import type { RowView, Tile } from "../types";

export interface CurrentRow {
  letters: string[];
  tiles: Tile[];
}

interface Props {
  rows: RowView[];
  current: CurrentRow | null;
  onCycleTile: (index: number) => void;
  /** When false (practice mode), the active row shows letters only; colors come from the engine. */
  colorable?: boolean;
  /** When false (practice mode), the per-row realized-bits label is hidden. */
  showBits?: boolean;
}

export function TileBoard({ rows, current, onCycleTile, colorable = true, showBits = true }: Props) {
  const total = 6;
  const lockedCount = rows.length;
  const hasCurrent = current !== null;

  const lines = [];
  for (let r = 0; r < total; r++) {
    if (r < lockedCount) {
      const row = rows[r];
      lines.push(
        <div className="board-row locked" key={`l${r}`}>
          {row.tiles.map((t, i) => (
            <div className={`tile ${t}`} key={i}>
              {row.word[i]}
            </div>
          ))}
          {showBits && (
            <span className="muted" title="information actually gained">
              {row.realizedBits.toFixed(1)} bits
            </span>
          )}
        </div>
      );
    } else if (r === lockedCount && hasCurrent) {
      lines.push(
        <div className="board-row" key="cur">
          {current!.tiles.map((t, i) => (
            <div
              className={colorable ? `tile ${t}` : "tile filled"}
              key={i}
              onClick={colorable ? () => onCycleTile(i) : undefined}
              title={colorable ? "click to cycle gray, yellow, green" : undefined}
            >
              {current!.letters[i] ?? ""}
            </div>
          ))}
        </div>
      );
    } else {
      lines.push(
        <div className="board-row" key={`e${r}`}>
          {[0, 1, 2, 3, 4].map((i) => (
            <div className="tile" key={i} />
          ))}
        </div>
      );
    }
  }
  return <div className="board">{lines}</div>;
}
