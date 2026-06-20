import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, History, ListTree } from "lucide-react";
import type { CandidatesView, WeightedWord } from "../types";

interface Props {
  cands: CandidatesView | null;
}

type SortKey = "weight" | "alpha";

const WEIGHT_HELP =
  "Relative weight — how likely this word is the answer, from word frequency (reduced if it was recently a Wordle answer). Higher = more likely.";

function sortWords(words: WeightedWord[], key: SortKey): WeightedWord[] {
  const copy = words.slice();
  if (key === "alpha") copy.sort((a, b) => a.word.localeCompare(b.word));
  else copy.sort((a, b) => b.weight - a.weight || a.word.localeCompare(b.word));
  return copy;
}

export function CandidateList({ cands }: Props) {
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState("");
  const [sort, setSort] = useState<SortKey>("weight");
  const [hidePast, setHidePast] = useState(false);
  const total = cands?.total ?? 0;

  const shown = useMemo(() => {
    if (!cands) return [];
    const f = filter.trim().toLowerCase();
    let filtered = cands.words;
    if (hidePast) filtered = filtered.filter((w) => w.pastAnswer === null);
    if (f) filtered = filtered.filter((w) => w.word.includes(f));
    return sortWords(filtered, sort);
  }, [cands, filter, sort, hidePast]);

  return (
    <div className="panel">
      <h2 className="clickable" onClick={() => setOpen((o) => !o)}>
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
        <ListTree className="icon" /> Candidates ({total.toLocaleString()})
      </h2>
      {open && cands && (
        <>
          <div className="cand-controls">
            <input
              type="text"
              placeholder="Search letters…"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
            <select value={sort} onChange={(e) => setSort(e.target.value as SortKey)}>
              <option value="weight">Sort: likelihood</option>
              <option value="alpha">Sort: A–Z</option>
            </select>
          </div>
          <label className="cand-toggle" title="Hide answers NYT has already used (today's answer is kept).">
            <span className="toggle">
              <input
                type="checkbox"
                checked={hidePast}
                onChange={(e) => setHidePast(e.target.checked)}
              />
              <span className="switch" />
            </span>
            <span className="muted">Hide past answers</span>
          </label>
          <div className="candidate-list">
            {shown.map((w) => (
              <div className="candidate" key={w.word}>
                <span className="w">
                  {w.word}
                  {w.pastAnswer && (
                    <span className="badge past" title={`previously an answer — used ${w.pastAnswer.daysAgo}d ago`}>
                      <History className="icon" />
                    </span>
                  )}
                </span>
                <span className="muted weight" title={WEIGHT_HELP}>
                  {(w.weight * 100).toFixed(1)}
                </span>
              </div>
            ))}
            {shown.length === 0 && <div className="muted">No candidates match “{filter}”.</div>}
          </div>
        </>
      )}
    </div>
  );
}
