import type { ReactNode } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  CalendarClock,
  CheckCircle2,
  ListChecks,
  Loader2,
  ReceiptText,
  Send,
  Sparkles,
  TrendingUp,
  Wallet,
  XCircle,
} from 'lucide-react';
import { toast } from 'sonner';

import { api, errorMessage } from '../lib/api';
import { formatDateTime, formatRupiah } from '../lib/format';
import { scoreTheme } from '../lib/theme';
import type { ReadinessCard as ReadinessCardData } from '../lib/types';
import { cn } from '../lib/utils';
import { DocumentsChecklist } from './DocumentsChecklist';
import { ScoreGauge } from './ScoreGauge';
import { Badge } from './ui/badge';
import { Button } from './ui/button';

interface ReadinessCardProps {
  card: ReadinessCardData;
  applicationId: string | null;
  applicantId: string;
  status: string | null;
}

function Metric({ icon, label, value }: { icon: ReactNode; label: string; value: string }) {
  return (
    <div className="rounded-xl border border-slate-100 bg-slate-50/80 px-2.5 py-2">
      <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wide text-slate-500">
        <span className="text-emerald-600 [&_svg]:h-3 [&_svg]:w-3">{icon}</span>
        {label}
      </div>
      <p className="mt-1 text-[13px] font-bold leading-tight text-slate-900">{value}</p>
    </div>
  );
}

/**
 * Agent 1's readiness card shown inline in the UMKM chat. Every number comes
 * from the deterministic Rust engine; this component only presents it and
 * lets the UMKM submit the draft application to the BPR.
 */
export function ReadinessCard({ card, applicationId, applicantId, status }: ReadinessCardProps) {
  const queryClient = useQueryClient();
  const theme = scoreTheme(card.score, 'readiness');

  const submit = useMutation({
    mutationFn: () => {
      if (!applicationId) throw new Error('Pengajuan belum tersedia untuk dikirim.');
      return api.submitApplication(applicationId);
    },
    onSuccess: async () => {
      toast.success('Pengajuan terkirim ke BPR', {
        description: 'Tim analis kredit akan meninjau pengajuanmu. Pantau kabar selanjutnya di chat ini.',
      });
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ['messages', applicantId] }),
        queryClient.invalidateQueries({ queryKey: ['applications'] }),
      ]);
      if (applicationId) {
        queryClient.invalidateQueries({ queryKey: ['application', applicationId] });
      }
    },
    onError: (error) => {
      toast.error('Gagal mengirim pengajuan', { description: errorMessage(error) });
    },
  });

  const currentStatus = submit.isSuccess ? 'submitted' : status ?? 'draft';
  const isDraft = currentStatus === 'draft';

  const requestedNote = (() => {
    if (card.requested_amount <= 0) return null;
    if (card.recommended_limit <= 0) {
      return 'Belum ada plafon yang disarankan. Lengkapi data usaha atau turunkan pengajuan agar angsuran terjangkau.';
    }
    if (card.requested_amount > card.recommended_limit) {
      return 'Sesuaikan pengajuan ke saran plafon agar angsuran lebih nyaman dibanding kemampuan bayarmu.';
    }
    return 'Plafon pengajuanmu masih dalam batas kemampuan angsuran.';
  })();

  return (
    <div className="flex w-full items-start gap-2 pl-1 animate-fade-up">
      <div className="mt-1 hidden h-7 w-7 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white shadow-sm sm:flex">
        <Sparkles className="h-3.5 w-3.5" />
      </div>
      <div className="w-full overflow-hidden rounded-2xl border border-emerald-100 bg-white shadow-md">
        <div className="flex items-center justify-between gap-2 bg-gradient-to-r from-emerald-600 to-teal-600 px-4 py-2.5 text-white">
          <span className="flex items-center gap-1.5 text-[11px] font-bold uppercase tracking-wider">
            <Sparkles className="h-3.5 w-3.5" />
            Kartu Kesiapan Kredit
          </span>
          <span className="text-[10px] font-medium text-emerald-50/90">{formatDateTime(card.generated_at)}</span>
        </div>

        <div className="space-y-3.5 p-4">
          <div className="flex items-center gap-3.5">
            <ScoreGauge score={card.score} size={86} mode="readiness" />
            <div className="min-w-0 space-y-1.5">
              <Badge variant={theme.badge}>{card.category}</Badge>
              <p className="text-xs leading-relaxed text-slate-600">{card.summary}</p>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <Metric
              icon={<TrendingUp />}
              label="Omzet bulanan"
              value={formatRupiah(card.avg_monthly_revenue)}
            />
            <Metric
              icon={<ReceiptText />}
              label="Biaya bulanan"
              value={formatRupiah(card.avg_monthly_expenses)}
            />
            <Metric
              icon={<Wallet />}
              label="Laba bersih"
              value={formatRupiah(card.avg_monthly_net_profit)}
            />
            <Metric
              icon={<CalendarClock />}
              label="Kemampuan angsuran"
              value={`${formatRupiah(card.installment_capacity)}/bln`}
            />
          </div>

          <div className="rounded-xl border border-emerald-100 bg-emerald-50/70 p-3">
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="text-[10px] font-bold uppercase tracking-wider text-emerald-700">
                  Saran plafon
                </p>
                <p className="mt-0.5 text-lg font-extrabold leading-tight text-emerald-900">
                  {card.recommended_limit > 0 ? formatRupiah(card.recommended_limit) : 'Belum dapat disarankan'}
                </p>
              </div>
              <div className="text-right">
                <p className="text-[10px] font-bold uppercase tracking-wider text-emerald-700">Tenor</p>
                <p className="mt-0.5 text-sm font-bold leading-tight text-emerald-900">
                  {card.recommended_tenor_months} bulan
                </p>
              </div>
            </div>
            {card.requested_amount > 0 && (
              <p className="mt-2 border-t border-emerald-100 pt-2 text-[11px] leading-relaxed text-emerald-900/80">
                Pengajuanmu {formatRupiah(card.requested_amount)} (angsuran{' '}
                {formatRupiah(card.requested_installment)}/bulan). {requestedNote}
              </p>
            )}
          </div>

          <div>
            <p className="mb-1.5 text-xs font-bold text-slate-700">Kelengkapan dokumen</p>
            <DocumentsChecklist documents={card.documents} compact />
          </div>

          {card.steps.length > 0 && (
            <div>
              <p className="mb-1.5 flex items-center gap-1.5 text-xs font-bold text-slate-700">
                <ListChecks className="h-3.5 w-3.5 text-emerald-600" />
                Langkah berikutnya
              </p>
              <ol className="space-y-1.5">
                {card.steps.map((step, index) => (
                  <li key={`${index}-${step}`} className="flex gap-2 text-xs leading-relaxed text-slate-600">
                    <span className="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-emerald-100 text-[10px] font-bold text-emerald-700">
                      {index + 1}
                    </span>
                    <span>{step}</span>
                  </li>
                ))}
              </ol>
            </div>
          )}

          {isDraft ? (
            <div className="space-y-1.5 pt-0.5">
              <Button
                className="w-full"
                onClick={() => submit.mutate()}
                disabled={submit.isPending || !applicationId}
              >
                {submit.isPending ? (
                  <>
                    <Loader2 className="animate-spin" />
                    Mengirim pengajuan...
                  </>
                ) : (
                  <>
                    <Send />
                    Kirim ke BPR
                  </>
                )}
              </Button>
              <p className="text-center text-[10px] leading-relaxed text-muted-foreground">
                Data usaha dan ringkasan kesiapanmu akan dikirim ke analis kredit BPR untuk ditinjau.
              </p>
            </div>
          ) : currentStatus === 'approved' ? (
            <div className="flex items-start gap-2 rounded-xl border border-emerald-200 bg-emerald-50 px-3 py-2.5 text-emerald-800">
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
              <div className="text-xs leading-relaxed">
                <p className="font-bold">Pengajuan disetujui BPR</p>
                <p className="text-emerald-700">Silakan lanjutkan proses pencairan dengan analis kredit.</p>
              </div>
            </div>
          ) : currentStatus === 'rejected' ? (
            <div className="flex items-start gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-rose-800">
              <XCircle className="mt-0.5 h-4 w-4 shrink-0" />
              <div className="text-xs leading-relaxed">
                <p className="font-bold">Pengajuan belum disetujui BPR</p>
                <p className="text-rose-700">
                  Tanyakan alasannya kepada analis kredit, lalu perbaiki langkah di atas sebelum mengajukan lagi.
                </p>
              </div>
            </div>
          ) : (
            <div
              className={cn(
                'flex items-start gap-2 rounded-xl border border-emerald-200 bg-emerald-50 px-3 py-2.5 text-emerald-800',
              )}
            >
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
              <div className="text-xs leading-relaxed">
                <p className="font-bold">Pengajuan terkirim ke BPR</p>
                <p className="text-emerald-700">
                  Tim analis kredit akan meninjau pengajuanmu. Kamu bisa memantau perkembangannya di sini.
                </p>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
