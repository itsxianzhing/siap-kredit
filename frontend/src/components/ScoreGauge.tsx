import { scoreTheme } from '../lib/theme';
import { cn } from '../lib/utils';

interface ScoreGaugeProps {
  score: number;
  size?: number;
  strokeWidth?: number;
  /** `bpr` uses bank thresholds; `readiness` uses the UMKM-friendly thresholds. */
  mode?: 'bpr' | 'readiness';
  className?: string;
}

/** Circular SVG gauge: the number is always supplied by the Rust scoring engine. */
export function ScoreGauge({ score, size = 120, strokeWidth = 9, mode = 'bpr', className }: ScoreGaugeProps) {
  const clamped = Math.max(0, Math.min(100, score));
  const radius = 42;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - clamped / 100);
  const theme = scoreTheme(clamped, mode);

  return (
    <div
      className={cn('relative inline-flex shrink-0 items-center justify-center', className)}
      style={{ width: size, height: size }}
      role="img"
      aria-label={`Skor ${Math.round(clamped)} dari 100`}
    >
      <svg viewBox="0 0 100 100" className="h-full w-full -rotate-90">
        <circle cx="50" cy="50" r={radius} fill="none" stroke="#e2e8f0" strokeWidth={strokeWidth} />
        <circle
          cx="50"
          cy="50"
          r={radius}
          fill="none"
          stroke={theme.stroke}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={dashOffset}
          className="transition-[stroke-dashoffset] duration-700 ease-out"
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center">
        <span
          className={cn('font-extrabold leading-none tracking-tight', theme.text)}
          style={{ fontSize: Math.max(18, size * 0.3) }}
        >
          {Math.round(clamped)}
        </span>
        <span
          className="mt-0.5 font-medium text-muted-foreground"
          style={{ fontSize: Math.max(9, size * 0.105) }}
        >
          dari 100
        </span>
      </div>
    </div>
  );
}
