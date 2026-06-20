import { useState } from "react";
import { Eye } from "lucide-react";
import * as api from "../api";

type Stage = "closed" | "confirm" | "revealed";

interface Props {
  session: number | null;
}

export function PracticePeek({ session }: Props) {
  const [stage, setStage] = useState<Stage>("closed");
  const [word, setWord] = useState<string | null>(null);

  const reveal = async () => {
    if (session === null) return;
    setWord(await api.reveal(session));
    setStage("revealed");
  };

  return (
    <>
      <button
        className="cheat-btn"
        onClick={() => setStage("confirm")}
        title="Peek at the practice word"
        aria-label="Peek at the practice word"
      >
        <Eye className="icon" />
      </button>
      {stage !== "closed" && (
        <div className="modal-overlay" onClick={() => setStage("closed")}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            {stage === "confirm" ? (
              <>
                <h3>Reveal the practice word?</h3>
                <p className="muted">This shows the hidden word for this practice game.</p>
                <div className="controls">
                  <button className="primary" onClick={reveal}>
                    Show me
                  </button>
                  <button onClick={() => setStage("closed")}>Cancel</button>
                </div>
              </>
            ) : (
              <>
                {word ? (
                  <h3 className="cheat-word">{word}</h3>
                ) : (
                  <p className="muted">No practice word is set.</p>
                )}
                <div className="controls">
                  <button onClick={() => setStage("closed")}>Close</button>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </>
  );
}
