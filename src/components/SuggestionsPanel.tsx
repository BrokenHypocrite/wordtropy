import type { Suggestion } from "../types";

interface Props {
  suggestions: Suggestion[];
  loading: boolean;
  onPick: (word: string) => void;
}

function pastTitle(days: number): string {
  return `previously a Wordle answer — used ${days} day${days === 1 ? "" : "s"} ago`;
}

export function SuggestionsPanel({ suggestions, loading, onPick }: Props) {
  return (
    <div className="panel">
      <h2>Suggestions</h2>
      {loading && <p className="muted">Thinking…</p>}
      {!loading && suggestions.length === 0 && (
        <p className="muted">No candidates left — check the tile colors.</p>
      )}
      {suggestions.map((s) => (
        <div className="suggestion" key={s.word} onClick={() => onPick(s.word)}>
          <span className="word">
            {s.word}
            {s.isCandidate && <span className="badge" title="could be the answer">answer?</span>}
            {s.pastAnswer && (
              <span className="badge past" title={pastTitle(s.pastAnswer.daysAgo)}>
                ⟲ {s.pastAnswer.daysAgo}d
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
    </div>
  );
}
