import { useState } from "react";
import { Eye } from "lucide-react";
import * as api from "../api";

type Stage = "closed" | "confirm" | "revealed";

export function Cheat() {
  const [stage, setStage] = useState<Stage>("closed");
  const [word, setWord] = useState<string | null>(null);

  const reveal = async () => {
    setWord(await api.todaysWord(api.localToday()));
    setStage("revealed");
  };

  return (
    <>
      <button
        className="cheat-btn"
        onClick={() => setStage("confirm")}
        title="Cheat — reveal today's answer"
        aria-label="Cheat — reveal today's answer"
      >
        <Eye className="icon" />
      </button>
      {stage !== "closed" && (
        <div className="modal-overlay" onClick={() => setStage("closed")}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            {stage === "confirm" ? (
              <>
                <h3>Reveal today's word?</h3>
                <p className="muted">This shows today's actual Wordle answer. No takebacks.</p>
                <div className="controls">
                  <button className="primary" onClick={reveal}>
                    Yes, I'm a cheater
                  </button>
                  <button onClick={() => setStage("closed")}>Cancel</button>
                </div>
              </>
            ) : word ? (
              <>
                <h3 className="cheat-word">{word}</h3>
                <p className="muted">You cheater.</p>
                <div className="controls">
                  <button onClick={() => setStage("closed")}>Close</button>
                </div>
              </>
            ) : (
              <>
                <p className="muted">
                  Today's answer isn't in the bundled history yet — refresh the past-answers data.
                </p>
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
