import { useState } from "react";
import { ChevronDown, ChevronRight, Settings as SettingsIcon } from "lucide-react";
import type { Settings, WordListInfo } from "../types";

interface Props {
  settings: Settings;
  wordLists: WordListInfo[];
  onChange: (s: Settings) => void;
}

const HARD_MODE_HELP =
  "Hard mode: every guess must reuse all revealed hints — greens stay in place and yellows must appear. Off lets the solver play any word for maximum information (recommended).";

const POOL_HELP =
  "Which words can be the answer. Original = the 2,315 pre-NYT answers (reproduces the paper). Current = original + words NYT has since used (recommended). Full list = any valid guess (safest, never excludes a real answer).";

export function SettingsPanel({ settings, wordLists, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    onChange({ ...settings, [key]: value });

  return (
    <div className="panel settings">
      <h2 className="clickable" onClick={() => setOpen((o) => !o)}>
        {open ? <ChevronDown className="icon" /> : <ChevronRight className="icon" />}
        <SettingsIcon className="icon" /> Settings
      </h2>

      {open && (
        <>
          <label>
        Engine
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
        Past answers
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
