interface Props {
  size?: number;
  className?: string;
}

// Rounded green square with a white "W" rendered in the same font as the board tiles.
export function Logo({ size = 52, className = "logo" }: Props) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 100 100"
      role="img"
      aria-label="Wordtropy"
    >
      <rect x="2" y="2" width="96" height="96" rx="22" fill="var(--accent)" />
      <text
        x="50"
        y="50"
        textAnchor="middle"
        dominantBaseline="central"
        fontFamily="var(--font)"
        fontWeight="700"
        fontSize="62"
        fill="#ffffff"
      >
        W
      </text>
    </svg>
  );
}
