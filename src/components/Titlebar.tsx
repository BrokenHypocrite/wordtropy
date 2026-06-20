import { Info, Minus, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Logo } from "./Logo";

function openHelp() {
  const w = new WebviewWindow("help", {
    url: "help.html",
    title: "About Wordtropy",
    width: 720,
    height: 820,
    minWidth: 520,
    minHeight: 480,
  });
  // If a help window already exists, creation errors, so ignore it.
  w.once("tauri://error", () => {});
}

interface Props {
  mode: "assist" | "practice";
  onMode: (m: "assist" | "practice") => void;
}

export function Titlebar({ mode, onMode }: Props) {
  const win = getCurrentWindow();
  return (
    <div className="titlebar" data-tauri-drag-region>
      <div className="tb-left" data-tauri-drag-region>
        <Logo size={18} />
        <span className="tb-title" data-tauri-drag-region>
          Wordtropy
        </span>
      </div>
      <div className="tb-center mode-switch">
        <button className={mode === "assist" ? "active" : ""} onClick={() => onMode("assist")}>
          Assist
        </button>
        <button className={mode === "practice" ? "active" : ""} onClick={() => onMode("practice")}>
          Practice
        </button>
      </div>
      <div className="tb-right">
        <button
          className="tb-btn tb-info"
          title="About & how to use"
          aria-label="About"
          onClick={openHelp}
        >
          <Info className="icon" />
        </button>
        <button
          className="tb-btn"
          title="Minimize"
          aria-label="Minimize"
          onClick={() => win.minimize()}
        >
          <Minus className="icon" />
        </button>
        <button
          className="tb-btn tb-close"
          title="Close"
          aria-label="Close"
          onClick={() => win.close()}
        >
          <X className="icon" />
        </button>
      </div>
    </div>
  );
}
