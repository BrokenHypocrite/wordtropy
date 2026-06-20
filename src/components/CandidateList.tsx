import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, History, ListTree } from "lucide-react";
import type { CandidatesView, WeightedWord } from "../types";

interface Props {
  cands: CandidatesView | null;
  open: boolean;
  onToggle: () => void;
}

type SortKey = "weight" | "entropy" | "prior" | "alpha";

const HELP = {
  info: "Expected information (bits) gained if you guess this word now; higher splits the remaining set more.",
  freq: "Word-frequency prior (how common the word is in English).",
  likely:
    "Likelihood that this is the answer; frequency reduced if it was recently a Wordle answer. Higher = more likely.",
};

function sortWords(words: WeightedWord[], key: SortKey): WeightedWord[] {
  const copy = words.slice();
  const num = (v: number | null) => (v === null ? -1 : v);
  switch (key) {
    case "alpha":
      copy.sort((a, b) => a.word.localeCompare(b.word));
      break;
    case "entropy":
      copy.sort((a, b) => num(b.entropy) - num(a.entropy) || a.word.localeCompare(b.word));
      break;
    case "prior":
      copy.sort((a, b) => b.prior - a.prior || a.word.localeCompare(b.word));
      break;
    default:
      copy.sort((a, b) => b.weight - a.weight || a.word.localeCompare(b.word));
  }
  return copy;
}

export function CandidateList({ cands, open, onToggle }: Props) {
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
    <div className={open ? "panel grow expanded" : "panel"}>
      <h2 className="clickable" onClick={onToggle}>
        <ListTree className="icon" /> Candidates ({total.toLocaleString()})
        <span className="spacer" />
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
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
              <option value="entropy">Sort: info (bits)</option>
              <option value="prior">Sort: frequency</option>
              <option value="alpha">Sort: A–Z</option>
            </select>
          </div>
          <label className="cand-toggle" title="Hide answers NYT has already used (today's answer is kept).">
            <span className="toggle">
              <input type="checkbox" checked={hidePast} onChange={(e) => setHidePast(e.target.checked)} />
              <span className="switch" />
            </span>
            <span className="muted">Hide past answers</span>
          </label>
          <div className="candidate head">
            <span className="w muted">word</span>
            <span className="cstats">
              <span className="muted" title={HELP.info}>info</span>
              <span className="muted" title={HELP.freq}>freq</span>
              <span className="muted" title={HELP.likely}>likely</span>
            </span>
          </div>
          <div className="candidate-list">
            {shown.map((w) => (
              <div className="candidate" key={w.word}>
                <span className="w">
                  {w.word}
                  {w.pastAnswer && (
                    <span className="badge past" title={`previously an answer, used ${w.pastAnswer.daysAgo}d ago`}>
                      <History className="icon" />
                    </span>
                  )}
                </span>
                <span className="cstats">
                  <span title={HELP.info}>{w.entropy === null ? "-" : w.entropy.toFixed(2)}</span>
                  <span title={HELP.freq}>{(w.prior * 100).toFixed(0)}</span>
                  <span title={HELP.likely}>{(w.weight * 100).toFixed(1)}</span>
                </span>
              </div>
            ))}
            {shown.length === 0 && <div className="muted">No candidates match.</div>}
          </div>
        </>
      )}
    </div>
  );
}
