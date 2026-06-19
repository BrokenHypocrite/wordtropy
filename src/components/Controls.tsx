interface Props {
  canSubmit: boolean;
  canUndo: boolean;
  onSubmit: () => void;
  onUndo: () => void;
  onReset: () => void;
}

export function Controls({ canSubmit, canUndo, onSubmit, onUndo, onReset }: Props) {
  return (
    <div className="controls">
      <button className="primary" onClick={onSubmit} disabled={!canSubmit}>
        Submit row (Enter)
      </button>
      <button onClick={onUndo} disabled={!canUndo}>
        Undo
      </button>
      <button onClick={onReset}>Reset</button>
    </div>
  );
}
