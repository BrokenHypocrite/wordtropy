import { useState } from "react";
import { ChevronDown, ChevronRight, Settings as SettingsIcon } from "lucide-react";
import type { Settings, WordListInfo } from "../types";

interface Props {
  settings: Settings;
  wordLists: WordListInfo[];
  onChange: (s: Settings) => void;
}

const HARD_MODE_HELP =
  "Hard mode: every guess must reuse all revealed hints; greens stay in place and yellows must appear. Off lets the solver play any word for maximum information (recommended).";

const POOL_HELP =
  "Which words can be the answer. Original = the 2,315 pre-NYT answers (reproduces the paper). Curated = original + every word NYT has used. Full list = any valid guess (safest, never excludes a real answer; the default). All pools auto-include NYT's latest answers.";

const ENGINE_HELP =
  "Weighted + tiebreak: frequency-aware, minimizes expected guesses and prefers words that could win now (recommended, ~3.47 avg). Greedy entropy: the paper's pure maximum-information method.";

const TWO_STEP_HELP =
  "Two-step lookahead: refine the top suggestions by simulating one extra guess ahead. More accurate, but slower to compute. Off uses the fast one-step estimate.";

const PAST_ANSWER_HELP =
  "How previously-used answers are handled. Recency-weighted: down-weight recently-used words (NYT rarely repeats soon; recommended). Off: ignore answer history. Hard exclude: drop all past answers (risky if NYT reuses an old word). Today's answer is never penalized.";

export function SettingsPanel({ settings, wordLists, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    onChange({ ...settings, [key]: value });

  return (
    <div className={open ? "panel settings expanded" : "panel settings"}>
      <h2 className="clickable" onClick={() => setOpen((o) => !o)}>
        <SettingsIcon className="icon" /> Settings
        <span className="spacer" />
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
      </h2>

      {open && (
        <>
          <label>
        <span className="label-with-help" title={ENGINE_HELP}>
          Engine <span className="muted">(?)</span>
        </span>
        <select value={settings.mode} onChange={(e) => set("mode", e.target.value as Settings["mode"])}>
          <option value="weighted">Weighted + tiebreak</option>
          <option value="greedy">Greedy entropy (paper)</option>
        </select>
      </label>

      <label>
        <span className="label-with-help" title={POOL_HELP}>
          Answer pool <span className="muted">(?)</span>
        </span>
        <select value={settings.pool} onChange={(e) => set("pool", e.target.value as Settings["pool"])}>
          {wordLists.map((wl) => (
            <option value={wl.id} key={wl.id}>
              {wl.label} ({wl.count.toLocaleString()})
            </option>
          ))}
        </select>
      </label>

      <label>
        <span className="label-with-help" title={PAST_ANSWER_HELP}>
          Past answers <span className="muted">(?)</span>
        </span>
        <select
          value={settings.pastAnswerMode}
          onChange={(e) => set("pastAnswerMode", e.target.value as Settings["pastAnswerMode"])}
        >
          <option value="recency">Recency-weighted</option>
          <option value="off">Off</option>
          <option value="hardExclude">Hard exclude</option>
        </select>
      </label>

      <label>
        <span className="label-with-help" title={HARD_MODE_HELP}>
          Hard mode <span className="muted">(?)</span>
        </span>
        <span className="toggle">
          <input
            type="checkbox"
            checked={settings.hardMode}
            onChange={(e) => set("hardMode", e.target.checked)}
          />
          <span className="switch" />
        </span>
      </label>

      <label>
        <span className="label-with-help" title={TWO_STEP_HELP}>
          Two-step lookahead <span className="muted">(?)</span>
        </span>
        <span className="toggle">
          <input
            type="checkbox"
            checked={settings.twoStep}
            onChange={(e) => set("twoStep", e.target.checked)}
          />
          <span className="switch" />
        </span>
      </label>

      <label>
        Theme
        <select value={settings.theme} onChange={(e) => set("theme", e.target.value as Settings["theme"])}>
          <option value="dark">Dark</option>
          <option value="light">Light</option>
          <option value="colorblind">Color-blind</option>
        </select>
      </label>

          <p className="muted">Changing engine, pool, or past-answer mode starts a new game.</p>
        </>
      )}
    </div>
  );
}
