import { useState } from "react";
import { ChevronDown, ChevronRight, History, ListTree } from "lucide-react";
import type { CandidatesView } from "../types";

interface Props {
  cands: CandidatesView | null;
}

export function CandidateList({ cands }: Props) {
  const [open, setOpen] = useState(false);
  const total = cands?.total ?? 0;
  return (
    <div className="panel">
      <h2 className="clickable" onClick={() => setOpen((o) => !o)}>
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
        <ListTree className="icon" /> Candidates ({total.toLocaleString()})
      </h2>
      {open && cands && (
        <div className="candidate-list">
          {cands.words.map((w) => (
            <div className="candidate" key={w.word}>
              <span className="w">
                {w.word}
                {w.pastAnswer && (
                  <span className="badge past" title={`used ${w.pastAnswer.daysAgo}d ago`}>
                    <History className="icon" />
                  </span>
                )}
              </span>
              <span className="muted">{(w.weight * 100).toFixed(1)}</span>
            </div>
          ))}
          {cands.words.length < total && (
            <div className="muted">…and {(total - cands.words.length).toLocaleString()} more</div>
          )}
        </div>
      )}
    </div>
  );
}
