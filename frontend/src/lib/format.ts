const NBSP = /[\u00a0\u202f]/g;

const rupiahFormatter = new Intl.NumberFormat('id-ID', {
  style: 'currency',
  currency: 'IDR',
  maximumFractionDigits: 0,
});

const compactFormatter = new Intl.NumberFormat('id-ID', {
  notation: 'compact',
  maximumFractionDigits: 1,
});

const decimalFormatter = new Intl.NumberFormat('id-ID', {
  maximumFractionDigits: 1,
});

const percentFormatter = new Intl.NumberFormat('id-ID', {
  style: 'percent',
  maximumFractionDigits: 0,
});

const dateTimeFormatter = new Intl.DateTimeFormat('id-ID', {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
});

const dateFormatter = new Intl.DateTimeFormat('id-ID', {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
});

const dateLongFormatter = new Intl.DateTimeFormat('id-ID', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});

const timeFormatter = new Intl.DateTimeFormat('id-ID', {
  hour: '2-digit',
  minute: '2-digit',
});

function clean(text: string): string {
  return text.replace(NBSP, ' ');
}

function toDate(value: string | Date | null | undefined): Date | null {
  if (!value) return null;
  const date = value instanceof Date ? value : new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

/** Full rupiah, e.g. "Rp 27.836.786". Never throws on empty values. */
export function formatRupiah(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return clean(rupiahFormatter.format(value));
}

/** Compact rupiah for chart axes, e.g. "Rp 27,8 jt". */
export function formatRupiahShort(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return 'Rp 0';
  if (Math.abs(value) < 1000) return `Rp ${decimalFormatter.format(value)}`;
  return `Rp ${clean(compactFormatter.format(value))}`;
}

/** One-decimal number in Indonesian format (scores, weeks, etc.). */
export function formatDecimal(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return clean(decimalFormatter.format(value));
}

/** 0.948 -> "95%". */
export function formatPercent(fraction: number | null | undefined): string {
  if (fraction === null || fraction === undefined || !Number.isFinite(fraction)) return '—';
  return clean(percentFormatter.format(fraction));
}

export function formatDateTime(value: string | Date | null | undefined): string {
  const date = toDate(value);
  if (!date) return '—';
  return clean(dateTimeFormatter.format(date));
}

export function formatDate(value: string | Date | null | undefined): string {
  const date = toDate(value);
  if (!date) return '—';
  return clean(dateFormatter.format(date));
}

export function formatDateLong(value: string | Date | null | undefined): string {
  const date = toDate(value);
  if (!date) return '—';
  return clean(dateLongFormatter.format(date));
}

export function formatTime(value: string | Date | null | undefined): string {
  const date = toDate(value);
  if (!date) return '';
  return clean(timeFormatter.format(date));
}
