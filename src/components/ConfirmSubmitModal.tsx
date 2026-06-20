import type { CurrentRow } from "./TileBoard";

interface Props {
  current: CurrentRow;
  onCycleTile: (index: number) => void;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmSubmitModal({ current, onCycleTile, onConfirm, onCancel }: Props) {
  return (
    <div className="modal-overlay" onClick={onCancel}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>Colors match Wordle?</h3>
        <p className="muted">Click any tile to fix its color, then submit.</p>
        <div className="confirm-row">
          {current.tiles.map((t, i) => (
            <div
              className={`tile ${t}`}
              key={i}
              onClick={() => onCycleTile(i)}
              title="click to cycle gray, yellow, green"
            >
              {current.letters[i]}
            </div>
          ))}
        </div>
        <div className="controls">
          <button className="primary" onClick={onConfirm}>
            Submit
          </button>
          <button onClick={onCancel}>Cancel</button>
        </div>
      </div>
    </div>
  );
}
