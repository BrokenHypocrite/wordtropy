import { CornerDownLeft, RotateCcw, Undo } from "lucide-react";

interface Props {
  canSubmit: boolean;
  canUndo: boolean;
  onSubmit: () => void;
  onUndo: () => void;
  onReset: () => void;
  resetLabel?: string;
}

export function Controls({ canSubmit, canUndo, onSubmit, onUndo, onReset, resetLabel = "Reset" }: Props) {
  return (
    <div className="controls">
      <button className="primary" onClick={onSubmit} disabled={!canSubmit}>
        <CornerDownLeft className="icon" /> Submit row
      </button>
      <button onClick={onUndo} disabled={!canUndo}>
        <Undo className="icon" /> Undo
      </button>
      <button onClick={onReset} title={resetLabel} aria-label={resetLabel}>
        <RotateCcw className="icon" />
      </button>
    </div>
  );
}
