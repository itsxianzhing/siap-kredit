export type BadgeTone =
  | 'default'
  | 'secondary'
  | 'outline'
  | 'destructive'
  | 'warning'
  | 'success'
  | 'info'
  | 'muted';

export interface ScoreTheme {
  stroke: string;
  text: string;
  bg: string;
  border: string;
  bar: string;
  badge: BadgeTone;
}

const THEMES: Record<'emerald' | 'amber' | 'orange' | 'rose' | 'slate', ScoreTheme> = {
  emerald: {
    stroke: '#059669',
    text: 'text-emerald-700',
    bg: 'bg-emerald-50',
    border: 'border-emerald-200',
    bar: 'bg-emerald-500',
    badge: 'success',
  },
  amber: {
    stroke: '#d97706',
    text: 'text-amber-700',
    bg: 'bg-amber-50',
    border: 'border-amber-200',
    bar: 'bg-amber-500',
    badge: 'warning',
  },
  orange: {
    stroke: '#ea580c',
    text: 'text-orange-700',
    bg: 'bg-orange-50',
    border: 'border-orange-200',
    bar: 'bg-orange-500',
    badge: 'warning',
  },
  rose: {
    stroke: '#e11d48',
    text: 'text-rose-700',
    bg: 'bg-rose-50',
    border: 'border-rose-200',
    bar: 'bg-rose-500',
    badge: 'destructive',
  },
  slate: {
    stroke: '#94a3b8',
    text: 'text-slate-600',
    bg: 'bg-slate-100',
    border: 'border-slate-200',
    bar: 'bg-slate-400',
    badge: 'muted',
  },
};

/**
 * Colour palette for a score. BPR thresholds follow the bank-facing labels
 * (Layak / Layak dengan catatan / Perlu perbaikan / Belum layak); readiness
 * follows the UMKM-facing labels (Siap / Cukup siap / Belum siap).
 */
export function scoreTheme(score: number | null | undefined, mode: 'bpr' | 'readiness' = 'bpr'): ScoreTheme {
  if (score === null || score === undefined || !Number.isFinite(score)) return THEMES.slate;
  if (mode === 'readiness') {
    if (score >= 75) return THEMES.emerald;
    if (score >= 60) return THEMES.amber;
    return THEMES.rose;
  }
  if (score >= 80) return THEMES.emerald;
  if (score >= 65) return THEMES.amber;
  if (score >= 50) return THEMES.orange;
  return THEMES.rose;
}

export function riskMeta(level: string | null | undefined): { label: string; badge: BadgeTone } {
  switch (level) {
    case 'rendah':
      return { label: 'Risiko rendah', badge: 'success' };
    case 'sedang':
      return { label: 'Risiko sedang', badge: 'warning' };
    case 'tinggi':
      return { label: 'Risiko tinggi', badge: 'destructive' };
    default:
      return { label: 'Risiko belum dinilai', badge: 'muted' };
  }
}

export function severityMeta(severity: string): { label: string; badge: BadgeTone } {
  switch (severity) {
    case 'high':
      return { label: 'Risiko tinggi', badge: 'destructive' };
    case 'medium':
      return { label: 'Perlu dicek', badge: 'warning' };
    case 'low':
      return { label: 'Info', badge: 'info' };
    default:
      return { label: severity, badge: 'muted' };
  }
}
