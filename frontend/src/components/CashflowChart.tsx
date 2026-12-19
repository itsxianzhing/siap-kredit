import { Info } from 'lucide-react';
import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';

import { formatRupiah, formatRupiahShort } from '../lib/format';
import type { MonthCashflow } from '../lib/types';

interface CashflowChartProps {
  months: MonthCashflow[];
}

const TOOLTIP_STYLE = {
  borderRadius: 12,
  borderColor: '#e2e8f0',
  fontSize: 12,
  boxShadow: '0 8px 24px rgba(15, 23, 42, 0.08)',
};

/** Deterministic monthly cashflow (omzet, biaya, laba bersih) rendered with Recharts. */
export function CashflowChart({ months }: CashflowChartProps) {
  if (months.length === 0) {
    return (
      <div className="flex h-[260px] items-center justify-center rounded-xl border border-dashed bg-slate-50/60 text-sm text-muted-foreground">
        Belum ada data arus kas untuk ditampilkan.
      </div>
    );
  }

  const hasExtrapolated = months.some((month) => month.extrapolated);

  return (
    <div>
      <div className="h-[280px] w-full">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={months} margin={{ top: 8, right: 8, left: 0, bottom: 0 }} barCategoryGap="22%">
            <CartesianGrid strokeDasharray="3 3" vertical={false} stroke="#e2e8f0" />
            <XAxis
              dataKey="label"
              tickLine={false}
              axisLine={false}
              tick={{ fontSize: 12, fill: '#64748b' }}
              dy={6}
            />
            <YAxis
              tickFormatter={(value) => formatRupiahShort(Number(value))}
              tickLine={false}
              axisLine={false}
              width={72}
              tick={{ fontSize: 11, fill: '#64748b' }}
            />
            <Tooltip
              cursor={{ fill: 'rgba(16, 185, 129, 0.07)' }}
              contentStyle={TOOLTIP_STYLE}
              labelStyle={{ fontWeight: 700, color: '#0f172a', marginBottom: 4 }}
              formatter={(value) => formatRupiah(Number(value))}
            />
            <Legend
              iconType="circle"
              iconSize={8}
              wrapperStyle={{ fontSize: 12, paddingTop: 10, color: '#475569' }}
            />
            <Bar dataKey="revenue" name="Omzet" fill="#059669" radius={[6, 6, 0, 0]} maxBarSize={34} />
            <Bar dataKey="expenses" name="Biaya" fill="#f59e0b" radius={[6, 6, 0, 0]} maxBarSize={34} />
            <Bar dataKey="net_profit" name="Laba bersih" fill="#0284c7" radius={[6, 6, 0, 0]} maxBarSize={34} />
          </BarChart>
        </ResponsiveContainer>
      </div>
      {hasExtrapolated && (
        <p className="mt-3 flex items-start gap-1.5 text-xs leading-relaxed text-muted-foreground">
          <Info className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          Data usaha belum mencakup satu bulan penuh, sehingga angka bulanan diproyeksikan ke 30 hari
          (ekstrapolasi) oleh mesin perhitungan.
        </p>
      )}
    </div>
  );
}
