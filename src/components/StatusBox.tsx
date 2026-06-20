import { CircleCheck, CircleX, Info } from "lucide-react";

export type StatusKind = "solved" | "lost" | "info";

interface Props {
  kind: StatusKind;
  text: string;
}

const ICONS = {
  solved: CircleCheck,
  lost: CircleX,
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
