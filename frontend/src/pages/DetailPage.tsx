import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  AlertCircle,
  AlertTriangle,
  ArrowLeft,
  CalendarClock,
  CheckCircle2,
  CheckSquare,
  ClipboardCheck,
  FileSearch,
  FileText,
  Info,
  Loader2,
  PiggyBank,
  ReceiptText,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  TrendingUp,
  XCircle,
  type LucideIcon,
} from 'lucide-react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { toast } from 'sonner';

import { CashflowChart } from '../components/CashflowChart';
import { DocumentsChecklist } from '../components/DocumentsChecklist';
import { MonitoringCard } from '../components/MonitoringCard';
import { ScoreGauge } from '../components/ScoreGauge';
import { StatusBadge } from '../components/StatusBadge';
import { Badge } from '../components/ui/badge';
import { Button, buttonVariants } from '../components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '../components/ui/card';
import { Skeleton } from '../components/ui/skeleton';
import { api, errorMessage } from '../lib/api';
import { formatDateTime, formatDecimal, formatPercent, formatRupiah } from '../lib/format';
import { riskMeta, scoreTheme, severityMeta } from '../lib/theme';
import type { ApplicationDetail } from '../lib/types';
import { cn } from '../lib/utils';

const DISCLAIMER = 'Draft dibuat oleh AI. Keputusan akhir ada pada analis kredit.';

function SummaryCard({
  icon: Icon,
  iconClass,
  label,
  value,
  hint,
}: {
  icon: LucideIcon;
  iconClass: string;
  label: string;
  value: string;
  hint: string;
}) {
  return (
    <Card className="transition-shadow hover:shadow-md">
      <CardContent className="p-5">
        <div className="flex items-start justify-between gap-2">
          <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">{label}</p>
          <span className={cn('flex h-8 w-8 shrink-0 items-center justify-center rounded-lg', iconClass)}>
            <Icon className="h-4 w-4" />
          </span>
        </div>
        <p className="mt-2 text-2xl font-extrabold leading-tight tracking-tight text-slate-900 tabular-nums">
          {value}
        </p>
        <p className="mt-1 text-xs leading-relaxed text-muted-foreground">{hint}</p>
      </CardContent>
    </Card>
  );
}

function DetailLoading() {
  return (
    <div className="mx-auto w-full max-w-7xl space-y-6 px-4 py-6 sm:px-6 sm:py-8">
      <Skeleton className="h-4 w-40" />
      <Card>
        <CardContent className="space-y-4 p-6">
          <Skeleton className="h-8 w-72" />
          <Skeleton className="h-4 w-96 max-w-full" />
          <div className="flex gap-2">
            <Skeleton className="h-10 w-40 rounded-xl" />
            <Skeleton className="h-10 w-44 rounded-xl" />
          </div>
        </CardContent>
      </Card>
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {[0, 1, 2, 3].map((item) => (
          <Card key={item}>
            <CardContent className="space-y-3 p-5">
              <Skeleton className="h-3 w-24" />
              <Skeleton className="h-7 w-36" />
              <Skeleton className="h-3 w-28" />
            </CardContent>
          </Card>
        ))}
      </div>
      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_380px]">
        <div className="space-y-6">
          <Card>
            <CardContent className="p-6">
              <Skeleton className="h-5 w-48" />
              <Skeleton className="mt-4 h-[280px] w-full rounded-xl" />
            </CardContent>
          </Card>
          <Card>
            <CardContent className="space-y-4 p-6">
              <Skeleton className="h-5 w-56" />
              <Skeleton className="h-32 w-full rounded-2xl" />
              {[0, 1, 2].map((item) => (
                <Skeleton key={item} className="h-20 w-full rounded-xl" />
              ))}
            </CardContent>
          </Card>
        </div>
        <div className="space-y-6">
          <Card>
            <CardContent className="space-y-4 p-6">
              <Skeleton className="h-5 w-44" />
              <Skeleton className="h-28 w-full rounded-xl" />
              <Skeleton className="h-24 w-full rounded-xl" />
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
}

/**
 * Agent 2 application detail: deterministic numbers, explainable score,
 * AI narrative, anomaly flags and recommendation, plus entry points to run
 * analysis and open/generate the editable credit memo.
 */
export function DetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const applicationId = id ?? '';

  const query = useQuery({
    queryKey: ['application', applicationId],
    queryFn: () => api.getApplication(applicationId),
    enabled: Boolean(applicationId),
    refetchInterval: 3000,
  });

  const analyze = useMutation({
    mutationFn: () => api.analyzeApplication(applicationId),
    onSuccess: (detail) => {
      queryClient.setQueryData<ApplicationDetail>(['application', applicationId], detail);
      void queryClient.invalidateQueries({ queryKey: ['applications'] });
      toast.success('Analisis selesai', {
        description: 'Skor, temuan anomali, rekomendasi, dan narasi AI sudah diperbarui.',
      });
    },
    onError: (error) => {
      toast.error('Analisis gagal dijalankan', { description: errorMessage(error) });
    },
  });

  const memo = useMutation({
    mutationFn: () => api.generateMemo(applicationId),
    onSuccess: (response) => {
      queryClient.setQueryData<ApplicationDetail>(['application', applicationId], (previous) =>
        previous
          ? { ...previous, application: { ...previous.application, memo: response.memo } }
          : previous,
      );
      void queryClient.invalidateQueries({ queryKey: ['applications'] });
      toast.success('Credit memo berhasil disusun', {
        description: 'Memo siap ditinjau dan diedit sebelum keputusan diambil.',
      });
      navigate(`/bpr/${applicationId}/memo`);
    },
    onError: (error) => {
      toast.error('Gagal menyusun credit memo', { description: errorMessage(error) });
    },
  });

  if (!applicationId) {
    return (
      <div className="mx-auto w-full max-w-3xl px-4 py-12 text-center">
        <h1 className="text-lg font-bold text-slate-900">Pengajuan tidak ditemukan</h1>
        <Link to="/bpr" className={cn(buttonVariants({ variant: 'default' }), 'mt-4')}>
          Kembali ke Dashboard
        </Link>
      </div>
    );
  }

  if (query.isLoading && !query.data) return <DetailLoading />;

  if (query.isError && !query.data) {
    return (
      <div className="mx-auto w-full max-w-3xl px-4 py-8 sm:px-6 sm:py-12">
        <Link
          to="/bpr"
          className="inline-flex items-center gap-1.5 text-sm font-semibold text-slate-600 transition-colors hover:text-emerald-700"
        >
          <ArrowLeft className="h-4 w-4" />
          Kembali ke Dashboard
        </Link>
        <Card className="mt-4 border-rose-200">
          <CardContent className="flex flex-col items-center px-6 py-12 text-center">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-rose-50 text-rose-600">
              <AlertCircle className="h-6 w-6" />
            </div>
            <h1 className="mt-3 text-lg font-bold text-slate-900">Pengajuan tidak dapat dimuat</h1>
            <p className="mt-1 max-w-md text-sm leading-relaxed text-muted-foreground">
              {errorMessage(query.error)}
            </p>
            <div className="mt-5 flex flex-wrap justify-center gap-2">
              <Button
                variant="outline"
                onClick={() => void query.refetch()}
                disabled={query.isFetching}
              >
                {query.isFetching ? <RefreshCw className="animate-spin" /> : <RefreshCw />}
                Coba lagi
              </Button>
              <Link to="/bpr" className={buttonVariants({ variant: 'default' })}>
                Kembali ke Dashboard
              </Link>
            </div>
          </CardContent>
        </Card>
      </div>
    );
  }

  const detail = query.data;
  if (!detail) return <DetailLoading />;

  const { application, applicant, finance, scoring, flags, documents, recommendation, analysis, monitoring } =
    detail;
  const noTransactions = finance.transaction_count === 0;

  const businessName = applicant.business_name ?? applicant.name;
  const metaItems = [
    applicant.name,
    applicant.business_type,
    applicant.location,
    applicant.years_running !== null ? `Usaha ${formatDecimal(applicant.years_running)} tahun` : null,
  ].filter((item): item is string => Boolean(item));

  const grossMargin =
    finance.avg_monthly_revenue > 0 ? finance.avg_monthly_net_profit / finance.avg_monthly_revenue : null;
  const expenseShare =
    finance.avg_monthly_revenue > 0 ? finance.avg_monthly_expenses / finance.avg_monthly_revenue : null;

  const providedCount = documents.filter((doc) => doc.provided).length;
  const risk = riskMeta(recommendation?.risk_level ?? finance.risk_level);
  const conditions =
    analysis && analysis.suggested_conditions.length > 0
      ? analysis.suggested_conditions
      : recommendation?.conditions ?? [];
  const conditionsFromAi = Boolean(analysis && analysis.suggested_conditions.length > 0);

  const decisionIsApproved = application.status === 'approved';
  const decisionIsRejected = application.status === 'rejected';
  const busy = analyze.isPending || memo.isPending;

  return (
    <div className="mx-auto w-full max-w-7xl px-4 py-6 sm:px-6 sm:py-8">
      <Link
        to="/bpr"
        className="inline-flex items-center gap-1.5 text-sm font-semibold text-slate-600 transition-colors hover:text-emerald-700"
      >
        <ArrowLeft className="h-4 w-4" />
        Kembali ke Dashboard
      </Link>

      {/* Header card */}
      <Card className="mt-3">
        <CardContent className="p-5 sm:p-6">
          <div className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2.5">
                <h1 className="text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">
                  {businessName}
                </h1>
                <StatusBadge status={application.status} />
              </div>
              <p className="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-slate-600">
                {metaItems.map((item, index) => (
                  <span key={`${item}-${index}`} className="inline-flex items-center gap-2">
                    {index > 0 && <span className="h-1 w-1 rounded-full bg-slate-300" aria-hidden="true" />}
                    {item}
                  </span>
                ))}
              </p>
              {applicant.purpose && (
                <p className="mt-1.5 text-sm leading-relaxed text-slate-600">
                  <span className="font-semibold text-slate-700">Tujuan pinjaman:</span> {applicant.purpose}
                </p>
              )}
            </div>

            <div className="flex shrink-0 flex-col gap-2 sm:flex-row lg:flex-col xl:flex-row">
              <Button
                onClick={() => analyze.mutate()}
                disabled={noTransactions || busy}
                title={
                  noTransactions
                    ? 'Belum ada data transaksi untuk dianalisis.'
                    : 'Hitung ulang skor dan minta AI menjelaskan hasilnya.'
                }
              >
                {analyze.isPending ? <Loader2 className="animate-spin" /> : <Sparkles />}
                {analyze.isPending ? 'Menganalisis...' : 'Analisis dengan AI'}
              </Button>
              <Button
                variant="outline"
                onClick={() => {
                  if (application.memo) navigate(`/bpr/${applicationId}/memo`);
                  else memo.mutate();
                }}
                disabled={noTransactions || busy}
                title={
                  noTransactions
                    ? 'Belum ada data transaksi untuk menyusun memo.'
                    : application.memo
                      ? 'Buka credit memo yang sudah dibuat.'
                      : 'Susun draft credit memo dari hasil analisis.'
                }
              >
                {memo.isPending ? <Loader2 className="animate-spin" /> : <FileText />}
                {memo.isPending
                  ? 'Menyusun memo...'
                  : application.memo
                    ? 'Lihat Credit Memo'
                    : 'Generate Credit Memo'}
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Decision banner */}
      {(decisionIsApproved || decisionIsRejected) && (
        <div
          className={cn(
            'mt-4 flex items-start gap-3 rounded-2xl border p-4',
            decisionIsApproved
              ? 'border-emerald-200 bg-emerald-50 text-emerald-900'
              : 'border-rose-200 bg-rose-50 text-rose-900',
          )}
        >
          {decisionIsApproved ? (
            <CheckCircle2 className="mt-0.5 h-5 w-5 shrink-0 text-emerald-600" />
          ) : (
            <XCircle className="mt-0.5 h-5 w-5 shrink-0 text-rose-600" />
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
              <p className="text-sm font-bold">
                {decisionIsApproved ? 'Pengajuan disetujui oleh analis' : 'Pengajuan ditolak oleh analis'}
              </p>
              <span className="text-xs opacity-75">
                Diputuskan {formatDateTime(application.decided_at)}
              </span>
            </div>
            {application.decision_reason && (
              <p className="mt-1.5 text-sm leading-relaxed">“{application.decision_reason}”</p>
            )}
            {application.analyst_note && (
              <p className="mt-1.5 text-xs leading-relaxed opacity-80">
                <span className="font-semibold">Catatan analis:</span> {application.analyst_note}
              </p>
            )}
          </div>
        </div>
      )}

      {/* Draft notice */}
      {application.status === 'draft' && (
        <div className="mt-4 flex items-start gap-2.5 rounded-2xl border border-sky-200 bg-sky-50 px-4 py-3 text-xs leading-relaxed text-sky-900">
          <Info className="mt-0.5 h-4 w-4 shrink-0 text-sky-600" />
          <p>
            <span className="font-bold">Pengajuan masih berstatus draft.</span> Nasabah belum mengirim
            pengajuan ini ke BPR. Analisis dan credit memo tetap dapat disiapkan, tetapi keputusan hanya
            bisa diambil setelah nasabah mengirim pengajuan.
          </p>
        </div>
      )}

      {noTransactions ? (
        <Card className="mt-6 border-dashed">
          <CardContent className="flex flex-col items-center justify-center px-6 py-14 text-center">
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-amber-50 text-amber-700">
              <FileSearch className="h-7 w-7" />
            </div>
            <h2 className="mt-4 text-lg font-bold text-slate-900">Data transaksi belum tersedia</h2>
            <p className="mt-1.5 max-w-lg text-sm leading-relaxed text-muted-foreground">
              Pengajuan ini belum memiliki catatan transaksi, sehingga skor, temuan anomali, dan rekomendasi
              belum bisa dihitung. Minta nasabah melengkapi data usaha lewat Pendamping UMKM terlebih
              dahulu.
            </p>
            <Link
              to="/umkm"
              className={cn(buttonVariants({ variant: 'default' }), 'mt-5')}
            >
              Buka Pendamping UMKM
            </Link>
          </CardContent>
        </Card>
      ) : (
        <>
          {/* Summary cards */}
          <div className="mt-6 grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <SummaryCard
              icon={TrendingUp}
              iconClass="bg-emerald-50 text-emerald-700"
              label="Rata-rata Omzet Bulanan"
              value={formatRupiah(finance.avg_monthly_revenue)}
              hint={`${finance.transaction_count} transaksi • ${formatDecimal(finance.weeks_of_data)} minggu data`}
            />
            <SummaryCard
              icon={ReceiptText}
              iconClass="bg-amber-50 text-amber-700"
              label="Rata-rata Biaya Bulanan"
              value={formatRupiah(finance.avg_monthly_expenses)}
              hint={
                expenseShare !== null
                  ? `${formatPercent(expenseShare)} dari omzet bulanan`
                  : 'Belum ada data omzet'
              }
            />
            <SummaryCard
              icon={PiggyBank}
              iconClass="bg-sky-50 text-sky-700"
              label="Rata-rata Laba Bersih"
              value={formatRupiah(finance.avg_monthly_net_profit)}
              hint={
                grossMargin !== null
                  ? `Margin bersih ${formatPercent(grossMargin)} dari omzet`
                  : 'Belum ada data omzet'
              }
            />
            <SummaryCard
              icon={CalendarClock}
              iconClass="bg-violet-50 text-violet-700"
              label="Kemampuan Angsuran"
              value={`${formatRupiah(finance.installment_capacity)}/bln`}
              hint={`Angsuran pengajuan ${formatRupiah(finance.requested_installment)} (${formatPercent(
                finance.installment_ratio,
              )} dari kemampuan)`}
            />
          </div>

          <div className="mt-6 grid gap-6 xl:grid-cols-[minmax(0,1fr)_380px]">
            {/* Left column */}
            <div className="min-w-0 space-y-6">
              <Card>
                <CardHeader className="flex-row items-start justify-between gap-3 space-y-0">
                  <div>
                    <CardTitle>Arus Kas Bulanan</CardTitle>
                    <CardDescription className="mt-1">
                      Perbandingan omzet, biaya, dan laba bersih dari transaksi yang tercatat.
                    </CardDescription>
                  </div>
                  <Badge variant="outline" className="shrink-0 bg-slate-50">
                    {finance.transaction_count} transaksi
                  </Badge>
                </CardHeader>
                <CardContent>
                  <CashflowChart months={finance.months} />
                </CardContent>
              </Card>

              {/* Score + factors */}
              <Card>
                <CardHeader>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <CardTitle>Skor Kelayakan &amp; Faktor Penilaian</CardTitle>
                    <Badge variant="outline" className="bg-slate-50">
                      <ShieldCheck />
                      Deterministik
                    </Badge>
                  </div>
                  <CardDescription>
                    Skor 0–100 dari enam faktor berbobot. Setiap poin memiliki alasan yang bisa ditelusuri.
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  {scoring ? (
                    <>
                      <div className="flex flex-col gap-4 rounded-2xl border bg-slate-50/70 p-4 sm:flex-row sm:items-center">
                        <ScoreGauge score={scoring.score} size={132} mode="bpr" />
                        <div className="min-w-0 space-y-2">
                          <Badge
                            variant={scoreTheme(scoring.score, 'bpr').badge}
                            className="px-3 py-1 text-xs"
                          >
                            {scoring.category}
                          </Badge>
                          <p className="text-sm leading-relaxed text-slate-600">
                            Skor dihitung oleh mesin aturan deterministik dari transaksi, profil usaha, dan
                            dokumen.
                            {analysis
                              ? ' Narasi AI di bawah hanya menjelaskan angka tersebut, bukan mengubahnya.'
                              : ' Klik “Analisis dengan AI” untuk mendapatkan narasi yang menjelaskan skor ini.'}
                          </p>
                        </div>
                      </div>

                      <div className="mt-5 space-y-3.5">
                        {scoring.factors.map((factor) => {
                          const ratio =
                            factor.max_points > 0
                              ? Math.max(0, Math.min(1, factor.points / factor.max_points))
                              : 0;
                          const barColor =
                            ratio >= 0.75
                              ? 'bg-emerald-500'
                              : ratio >= 0.5
                                ? 'bg-amber-500'
                                : 'bg-rose-500';
                          const explanation = analysis?.factor_explanations.find(
                            (item) => item.factor === factor.name,
                          )?.explanation;
                          return (
                            <div key={factor.name} className="rounded-xl border bg-white p-3.5">
                              <div className="flex items-center justify-between gap-3">
                                <p className="text-sm font-bold text-slate-900">{factor.name}</p>
                                <p className="shrink-0 text-xs font-bold tabular-nums text-slate-700">
                                  {formatDecimal(factor.points)}{' '}
                                  <span className="font-medium text-muted-foreground">
                                    / {formatDecimal(factor.max_points)} poin
                                  </span>
                                </p>
                              </div>
                              <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-slate-100">
                                <div
                                  className={cn('h-full rounded-full transition-all duration-700', barColor)}
                                  style={{ width: `${Math.round(ratio * 100)}%` }}
                                />
                              </div>
                              <p className="mt-2 text-xs leading-relaxed text-slate-600">
                                {factor.reason}
                              </p>
                              {explanation && (
                                <div className="mt-2 flex items-start gap-1.5 rounded-lg bg-emerald-50/70 px-2.5 py-2 text-xs leading-relaxed text-emerald-900">
                                  <Sparkles className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600" />
                                  <p>
                                    <span className="font-semibold">Penjelasan AI:</span> {explanation}
                                  </p>
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    </>
                  ) : (
                    <p className="rounded-xl border border-dashed p-4 text-sm text-muted-foreground">
                      Skor belum tersedia. Jalankan analisis untuk menghitungnya.
                    </p>
                  )}
                </CardContent>
              </Card>

              {/* AI narrative */}
              <Card>
                <CardHeader>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <CardTitle className="flex items-center gap-2">
                      <Sparkles className="h-4 w-4 text-emerald-600" />
                      Narasi Analisis AI
                    </CardTitle>
                    <Badge variant={analysis ? 'success' : 'muted'}>
                      {analysis ? 'Draft AI' : 'Belum dibuat'}
                    </Badge>
                  </div>
                  <CardDescription>
                    Ringkasan eksekutif, kekuatan, dan risiko yang disusun AI dari angka mesin analisis.
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  {analyze.isPending ? (
                    <div className="space-y-4" aria-live="polite">
                      <div className="rounded-xl border border-emerald-100 bg-emerald-50/40 p-4">
                        <p className="flex items-center gap-2 text-xs font-semibold text-emerald-800">
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          AI sedang menyusun ringkasan eksekutif...
                        </p>
                        <div className="mt-3 space-y-2">
                          <Skeleton className="h-3 w-full" />
                          <Skeleton className="h-3 w-11/12" />
                          <Skeleton className="h-3 w-3/4" />
                        </div>
                      </div>
                      <div className="grid gap-4 md:grid-cols-2">
                        {[0, 1].map((item) => (
                          <div key={item} className="space-y-2.5 rounded-xl border p-4">
                            <Skeleton className="h-4 w-28" />
                            <Skeleton className="h-3 w-full" />
                            <Skeleton className="h-3 w-10/12" />
                            <Skeleton className="h-3 w-8/12" />
                          </div>
                        ))}
                      </div>
                    </div>
                  ) : !analysis ? (
                    <div className="flex flex-col items-start gap-2 rounded-xl border border-dashed bg-slate-50/60 p-4 sm:flex-row sm:items-center sm:gap-3">
                      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-white text-emerald-700 shadow-sm ring-1 ring-slate-200">
                        <Sparkles className="h-4 w-4" />
                      </div>
                      <p className="text-sm leading-relaxed text-slate-600">
                        Narasi analisis belum dibuat. Klik tombol{' '}
                        <span className="font-semibold text-slate-800">“Analisis dengan AI”</span> di atas
                        untuk menghasilkan ringkasan eksekutif, kekuatan, risiko, syarat tambahan, dan
                        penjelasan tiap faktor.
                      </p>
                    </div>
                  ) : (
                    <div className="space-y-4">
                      <div className="rounded-xl border border-emerald-100 bg-emerald-50/50 p-4">
                        <p className="text-[11px] font-bold uppercase tracking-wider text-emerald-800">
                          Ringkasan Eksekutif
                        </p>
                        <p className="mt-1.5 text-sm leading-relaxed text-slate-700">
                          {analysis.executive_summary}
                        </p>
                      </div>
                      <div className="grid gap-4 md:grid-cols-2">
                        <div className="rounded-xl border p-4">
                          <p className="flex items-center gap-1.5 text-sm font-bold text-slate-900">
                            <CheckCircle2 className="h-4 w-4 text-emerald-600" />
                            Kekuatan
                          </p>
                          {analysis.strengths.length > 0 ? (
                            <ul className="mt-2.5 space-y-2">
                              {analysis.strengths.map((item, index) => (
                                <li
                                  key={`${index}-${item}`}
                                  className="flex gap-2 text-sm leading-relaxed text-slate-600"
                                >
                                  <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500" />
                                  <span>{item}</span>
                                </li>
                              ))}
                            </ul>
                          ) : (
                            <p className="mt-2 text-xs text-muted-foreground">Belum ada poin kekuatan.</p>
                          )}
                        </div>
                        <div className="rounded-xl border p-4">
                          <p className="flex items-center gap-1.5 text-sm font-bold text-slate-900">
                            <AlertTriangle className="h-4 w-4 text-amber-500" />
                            Risiko
                          </p>
                          {analysis.risks.length > 0 ? (
                            <ul className="mt-2.5 space-y-2">
                              {analysis.risks.map((item, index) => (
                                <li
                                  key={`${index}-${item}`}
                                  className="flex gap-2 text-sm leading-relaxed text-slate-600"
                                >
                                  <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-amber-500" />
                                  <span>{item}</span>
                                </li>
                              ))}
                            </ul>
                          ) : (
                            <p className="mt-2 text-xs text-muted-foreground">Belum ada poin risiko.</p>
                          )}
                        </div>
                      </div>
                    </div>
                  )}
                </CardContent>
              </Card>
            </div>

            {/* Right column */}
            <div className="min-w-0 space-y-6">
              {/* Recommendation */}
              <Card className="overflow-hidden">
                <CardHeader className="border-b bg-gradient-to-r from-emerald-50/80 to-white">
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <CardTitle>Rekomendasi Kredit</CardTitle>
                    <Badge variant={risk.badge}>{risk.label}</Badge>
                  </div>
                  <CardDescription>
                    Dihitung mesin aturan dari kemampuan angsuran, arus kas, dan temuan anomali.
                  </CardDescription>
                </CardHeader>
                <CardContent className="space-y-4 pt-5 sm:pt-5">
                  {recommendation ? (
                    <>
                      {recommendation.recommended_limit > 0 ? (
                        <div className="rounded-xl border border-emerald-100 bg-emerald-50/70 p-4">
                          <p className="text-[11px] font-bold uppercase tracking-wider text-emerald-700">
                            Saran plafon
                          </p>
                          <p className="mt-0.5 text-3xl font-extrabold tracking-tight text-emerald-900 tabular-nums">
                            {formatRupiah(recommendation.recommended_limit)}
                          </p>
                          <div className="mt-2.5 flex flex-wrap items-center gap-2 text-xs">
                            <Badge variant="outline" className="bg-white">
                              Tenor {recommendation.recommended_tenor_months} bulan
                            </Badge>
                            <span className="text-emerald-900/70">
                              Pengajuan {formatRupiah(recommendation.requested_amount)}
                            </span>
                          </div>
                          {recommendation.requested_amount > recommendation.recommended_limit && (
                            <p className="mt-2.5 text-xs leading-relaxed text-emerald-900/80">
                              Plafon yang diajukan melebihi saran. Sesuaikan ke{' '}
                              {formatRupiah(recommendation.recommended_limit)} atau gunakan tenor lebih
                              panjang agar angsuran nyaman.
                            </p>
                          )}
                        </div>
                      ) : (
                        <div className="rounded-xl border border-rose-200 bg-rose-50 p-4">
                          <p className="flex items-center gap-1.5 text-sm font-bold text-rose-800">
                            <AlertCircle className="h-4 w-4" />
                            Belum dapat direkomendasikan
                          </p>
                          <p className="mt-1.5 text-xs leading-relaxed text-rose-700">
                            Kemampuan angsuran belum cukup untuk plafon yang diajukan (
                            {formatRupiah(recommendation.requested_amount)}). Turunkan plafon, perpanjang
                            tenor, atau perbaiki arus kas terlebih dahulu.
                          </p>
                        </div>
                      )}

                      <dl className="grid grid-cols-2 gap-2.5 text-xs">
                        <div className="rounded-lg bg-slate-50 p-2.5">
                          <dt className="text-muted-foreground">Kemampuan angsuran</dt>
                          <dd className="mt-0.5 text-sm font-bold text-slate-900 tabular-nums">
                            {formatRupiah(recommendation.installment_capacity)}/bln
                          </dd>
                        </div>
                        <div className="rounded-lg bg-slate-50 p-2.5">
                          <dt className="text-muted-foreground">Angsuran pengajuan</dt>
                          <dd
                            className={cn(
                              'mt-0.5 text-sm font-bold tabular-nums',
                              recommendation.installment_ratio > 1 ? 'text-rose-700' : 'text-slate-900',
                            )}
                          >
                            {formatRupiah(recommendation.requested_installment)}/bln
                          </dd>
                        </div>
                        <div className="rounded-lg bg-slate-50 p-2.5">
                          <dt className="text-muted-foreground">Rasio angsuran</dt>
                          <dd
                            className={cn(
                              'mt-0.5 text-sm font-bold',
                              recommendation.installment_ratio > 1 ? 'text-rose-700' : 'text-slate-900',
                            )}
                          >
                            {formatPercent(recommendation.installment_ratio)} dari kemampuan
                          </dd>
                        </div>
                        <div className="rounded-lg bg-slate-50 p-2.5">
                          <dt className="text-muted-foreground">Batas plafon simulasi</dt>
                          <dd className="mt-0.5 text-sm font-bold text-slate-900 tabular-nums">
                            {formatRupiah(recommendation.max_loan)}
                          </dd>
                        </div>
                      </dl>

                      <div>
                        <p className="text-[11px] font-bold uppercase tracking-wider text-slate-500">
                          Risiko utama
                        </p>
                        {recommendation.main_risks.length > 0 ? (
                          <ul className="mt-2 space-y-1.5">
                            {recommendation.main_risks.map((item, index) => (
                              <li
                                key={`${index}-${item}`}
                                className="flex gap-2 text-xs leading-relaxed text-slate-700"
                              >
                                <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
                                <span>{item}</span>
                              </li>
                            ))}
                          </ul>
                        ) : (
                          <p className="mt-1.5 flex items-center gap-1.5 text-xs text-emerald-700">
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            Tidak ada risiko utama yang menonjol.
                          </p>
                        )}
                      </div>

                      <div>
                        <p className="text-[11px] font-bold uppercase tracking-wider text-slate-500">
                          Syarat tambahan
                        </p>
                        <ul className="mt-2 space-y-1.5">
                          {conditions.map((item, index) => (
                            <li
                              key={`${index}-${item}`}
                              className="flex gap-2 text-xs leading-relaxed text-slate-700"
                            >
                              <CheckSquare className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600" />
                              <span>{item}</span>
                            </li>
                          ))}
                        </ul>
                        {conditionsFromAi && (
                          <p className="mt-2 text-[10px] leading-relaxed text-muted-foreground">
                            Syarat tambahan disarikan AI dari rekomendasi deterministik.
                          </p>
                        )}
                      </div>
                    </>
                  ) : (
                    <p className="rounded-xl border border-dashed p-4 text-sm text-muted-foreground">
                      Rekomendasi belum tersedia. Jalankan analisis terlebih dahulu.
                    </p>
                  )}
                </CardContent>
              </Card>

              {/* Documents */}
              <Card>
                <CardHeader>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <CardTitle className="flex items-center gap-2">
                      <ClipboardCheck className="h-4 w-4 text-emerald-600" />
                      Kelengkapan Dokumen
                    </CardTitle>
                    <Badge variant={providedCount === documents.length ? 'success' : 'warning'}>
                      {providedCount}/{documents.length} tersedia
                    </Badge>
                  </div>
                  <CardDescription>Dokumen wajib sebelum pencairan kredit usaha.</CardDescription>
                </CardHeader>
                <CardContent>
                  <DocumentsChecklist documents={documents} />
                </CardContent>
              </Card>

              {/* Anomaly flags */}
              <Card>
                <CardHeader>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <CardTitle className="flex items-center gap-2">
                      <ShieldAlert className="h-4 w-4 text-amber-600" />
                      Temuan Anomali
                    </CardTitle>
                    <Badge variant={flags.length > 0 ? 'warning' : 'success'}>
                      {flags.length} temuan
                    </Badge>
                  </div>
                  <CardDescription>
                    Deteksi otomatis dari pola transaksi. Setiap temuan perlu diverifikasi analis.
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  {flags.length === 0 ? (
                    <div className="flex items-start gap-2 rounded-xl border border-emerald-100 bg-emerald-50/60 p-3.5 text-xs leading-relaxed text-emerald-800">
                      <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0" />
                      Tidak ada anomali yang terdeteksi dari pola transaksi saat ini.
                    </div>
                  ) : (
                    <ul className="space-y-3">
                      {flags.map((flag, index) => {
                        const meta = severityMeta(flag.severity);
                        return (
                          <li
                            key={`${flag.severity}-${flag.title}-${index}`}
                            className={cn(
                              'rounded-xl border p-3.5',
                              flag.severity === 'high'
                                ? 'border-rose-200 bg-rose-50/50'
                                : flag.severity === 'medium'
                                  ? 'border-amber-200 bg-amber-50/50'
                                  : 'border-slate-200 bg-slate-50',
                            )}
                          >
                            <div className="flex flex-wrap items-start justify-between gap-2">
                              <p className="text-sm font-bold leading-snug text-slate-900">{flag.title}</p>
                              <Badge variant={meta.badge}>{meta.label}</Badge>
                            </div>
                            <p className="mt-1.5 text-xs leading-relaxed text-slate-600">{flag.detail}</p>
                          </li>
                        );
                      })}
                    </ul>
                  )}
                </CardContent>
              </Card>
            </div>
          </div>

          {/* Bonus monitoring */}
          <div className="mt-6">
            <MonitoringCard applicationId={applicationId} snapshots={monitoring} />
          </div>
        </>
      )}

      <div className="mt-6 flex items-start justify-center gap-2 rounded-xl border border-slate-200 bg-white/70 px-4 py-3 text-center text-xs leading-relaxed text-slate-600">
        <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-slate-400" />
        <span>
          <span className="font-semibold text-slate-700">Catatan:</span> {DISCLAIMER} Semua angka dihitung
          oleh mesin aturan deterministik; AI hanya membantu menjelaskan dan menyusun draft.
        </span>
      </div>
    </div>
  );
}
