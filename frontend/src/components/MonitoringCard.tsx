import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Activity, AlertTriangle, CheckCircle2, Loader2, Play } from 'lucide-react';
import { toast } from 'sonner';

import { api, errorMessage } from '../lib/api';
import { formatDateTime, formatRupiah } from '../lib/format';
import type { MonitoringSnapshot } from '../lib/types';
import { Badge } from './ui/badge';
import { Button } from './ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from './ui/card';

interface MonitoringCardProps {
  applicationId: string;
  snapshots: MonitoringSnapshot[];
}

/**
 * Bonus: post-disbursement monitoring simulation. Calls the idempotent
 * `POST /api/applications/:id/monitor-demo` endpoint; the warning text and all
 * metrics are produced by the Rust engine (not by the frontend or the LLM).
 */
export function MonitoringCard({ applicationId, snapshots }: MonitoringCardProps) {
  const queryClient = useQueryClient();
  const latest = snapshots[0] ?? null;

  const simulate = useMutation({
    mutationFn: () => api.monitorDemo(applicationId),
    onSuccess: async (response) => {
      toast.success('Simulasi pemantauan selesai', { description: response.snapshot.warning });
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ['application', applicationId] }),
        queryClient.invalidateQueries({ queryKey: ['applications'] }),
      ]);
    },
    onError: (error) => {
      toast.error('Gagal menjalankan simulasi pemantauan', { description: errorMessage(error) });
    },
  });

  return (
    <Card className="overflow-hidden border-amber-200/80">
      <CardHeader className="border-b border-amber-100 bg-gradient-to-r from-amber-50/80 via-white to-emerald-50/50">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-100 text-amber-700">
              <Activity className="h-5 w-5" />
            </div>
            <div>
              <CardTitle className="flex flex-wrap items-center gap-2">
                Pemantauan Setelah Pencairan
                <Badge variant="warning">Fitur bonus</Badge>
              </CardTitle>
              <CardDescription className="mt-1">
                Simulasikan kondisi usaha pada bulan ke-6 setelah dana dicairkan untuk melihat peringatan dini
                dari mesin pemantauan.
              </CardDescription>
            </div>
          </div>
          {latest && (
            <Badge variant="success">
              <CheckCircle2 />
              Sudah disimulasikan
            </Badge>
          )}
        </div>
      </CardHeader>

      <CardContent className="pt-5 sm:pt-5">
        {!latest ? (
          <div className="flex flex-col items-start gap-3 sm:flex-row sm:items-center sm:justify-between">
            <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground">
              Belum ada data pemantauan. Klik tombol untuk menambahkan simulasi 56 hari transaksi terbaru
              (dengan penurunan omzet) lalu menjalankan deteksi anomali.
            </p>
            <Button
              variant="outline"
              className="shrink-0 border-amber-200 text-amber-900 hover:border-amber-300 hover:bg-amber-50 hover:text-amber-900"
              onClick={() => simulate.mutate()}
              disabled={simulate.isPending}
            >
              {simulate.isPending ? (
                <>
                  <Loader2 className="animate-spin" />
                  Mensimulasikan...
                </>
              ) : (
                <>
                  <Play />
                  Simulasikan Bulan ke-6
                </>
              )}
            </Button>
          </div>
        ) : (
          <div className="space-y-4">
            <div className="flex items-start gap-3 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-rose-800">
              <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0" />
              <div className="min-w-0">
                <p className="text-sm font-bold leading-snug">{latest.warning}</p>
                <p className="mt-1 text-xs leading-relaxed text-rose-700/90">
                  Peringatan dini bulan ke-{latest.month_index} • {latest.metrics.period_days} hari data
                  terbaru • disimulasikan {formatDateTime(latest.created_at)}
                </p>
              </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-3">
              <div className="rounded-xl border bg-white p-3.5">
                <p className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                  Omzet bulanan
                </p>
                <p className="mt-1 text-lg font-extrabold leading-tight text-slate-900">
                  {formatRupiah(latest.metrics.recent_monthly_revenue)}
                </p>
                <p className="mt-1 text-xs text-muted-foreground">
                  Sebelumnya {formatRupiah(latest.metrics.baseline_monthly_revenue)}
                </p>
              </div>
              <div className="rounded-xl border bg-white p-3.5">
                <p className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                  Laba bersih bulanan
                </p>
                <p
                  className={
                    latest.metrics.recent_monthly_net_profit < 0
                      ? 'mt-1 text-lg font-extrabold leading-tight text-rose-700'
                      : 'mt-1 text-lg font-extrabold leading-tight text-slate-900'
                  }
                >
                  {formatRupiah(latest.metrics.recent_monthly_net_profit)}
                </p>
                <p className="mt-1 text-xs text-muted-foreground">
                  Sebelumnya {formatRupiah(latest.metrics.baseline_monthly_net_profit)}
                </p>
              </div>
              <div className="rounded-xl border border-amber-200 bg-amber-50/60 p-3.5">
                <p className="text-[11px] font-semibold uppercase tracking-wide text-amber-800">
                  Penurunan omzet
                </p>
                <p className="mt-1 text-lg font-extrabold leading-tight text-amber-900">
                  {latest.metrics.drop_pct}%
                </p>
                <p className="mt-1 text-xs text-amber-800/80">Dibanding rata-rata sebelum pemantauan</p>
              </div>
            </div>

            <p className="text-xs leading-relaxed text-muted-foreground">
              Data pemantauan sudah masuk ke perhitungan ulang di halaman ini. Simulasi bersifat idempoten:
              menekan tombol lagi tidak akan menggandakan data.
            </p>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
