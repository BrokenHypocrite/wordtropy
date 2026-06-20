import type { CurrentRow } from "./TileBoard";

interface Props {
  current: CurrentRow;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmSubmitModal({ current, onConfirm, onCancel }: Props) {
  return (
    <div className="modal-overlay" onClick={onCancel}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>Colors match Wordle?</h3>
        <p className="muted">Check that each tile's color matches what the game showed.</p>
        <div className="confirm-row">
          {current.tiles.map((t, i) => (
            <div className={`tile ${t}`} key={i}>
              {current.letters[i]}
            </div>
          ))}
        </div>
        <div className="controls">
          <button className="primary" onClick={onConfirm}>
            Submit
          </button>
          <button onClick={onCancel}>Back</button>
        </div>
      </div>
    </div>
  );
}
