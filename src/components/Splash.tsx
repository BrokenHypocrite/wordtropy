import { Logo } from "./Logo";

interface Props {
  pct: number;
}

export function Splash({ pct }: Props) {
  return (
    <div className="splash">
      <Logo size={72} />
      <h2>Building solver tables</h2>
      <p className="muted">One-time setup for this word list. This is cached for next time.</p>
      <div className="bar">
        <div className="bar-fill" style={{ width: `${pct}%` }} />
      </div>
      <p className="muted">{pct}%</p>
    </div>
  );
}
