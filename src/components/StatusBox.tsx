import { CircleCheck, CircleX, Info, TriangleAlert } from "lucide-react";

export type StatusKind = "solved" | "lost" | "warn" | "info";

interface Props {
  kind: StatusKind;
  text: string;
}

const ICONS = {
  solved: CircleCheck,
  lost: CircleX,
  warn: TriangleAlert,
  info: Info,
};

export function StatusBox({ kind, text }: Props) {
  const Icon = ICONS[kind];
  return (
    <div className={`status-box ${kind}`}>
      <Icon className="icon" />
      <span>{text}</span>
    </div>
  );
}
