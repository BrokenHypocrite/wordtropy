import { ChevronDown, ChevronRight, Funnel, History, Lightbulb, Target } from "lucide-react";
import type { Suggestion } from "../types";

interface Props {
  suggestions: Suggestion[];
  loading: boolean;
  onPick: (word: string) => void;
  open: boolean;
  onToggle: () => void;
}

function pastTitle(days: number): string {
  return `previously a Wordle answer, used ${days} day${days === 1 ? "" : "s"} ago`;
}

export function SuggestionsPanel({ suggestions, loading, onPick, open, onToggle }: Props) {
  return (
    <div className={open ? "panel expanded" : "panel"}>
      <h2 className="clickable" onClick={onToggle}>
        <Lightbulb className="icon" /> Suggestions
        <span className="spacer" />
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
      </h2>
      {open && (
        <>
          {loading && <p className="muted">Thinking…</p>}
          {!loading && suggestions.length === 0 && (
            <p className="muted">No candidates left. Check the tile colors.</p>
          )}
          {suggestions.map((s) => (
            <div className="suggestion" key={s.word} onClick={() => onPick(s.word)}>
              <span className="word">
                {s.word}
                {s.isCandidate ? (
                  <span className="badge answer" title="Could be the answer">
                    <Target className="icon" />
                  </span>
                ) : (
                  <span
                    className="badge probe"
                    title="Not a likely answer, but a strong probe: it splits the remaining words to gain the most information (helps eliminate or confirm many at once)"
                  >
                    <Funnel className="icon" />
                  </span>
                )}
                {s.pastAnswer && (
                  <span className="badge past" title={pastTitle(s.pastAnswer.daysAgo)}>
                    <History className="icon" /> {s.pastAnswer.daysAgo}d
                  </span>
                )}
              </span>
              <span className="stats">
                <span title="expected information">
                  <b>{s.entropy.toFixed(2)}</b> bits
                </span>
                <span title="estimated guesses to finish">
                  ~<b>{s.expGuesses.toFixed(2)}</b> left
                </span>
              </span>
            </div>
          ))}
        </>
      )}
    </div>
  );
}
