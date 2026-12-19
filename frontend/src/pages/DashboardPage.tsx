import { useEffect, useMemo, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  AlertCircle,
  CheckCircle2,
  ChevronRight,
  Clock3,
  FileSearch,
  Inbox,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  XCircle,
  type LucideIcon,
} from 'lucide-react';
import { Link, useNavigate } from 'react-router-dom';

import { StatusBadge } from '../components/StatusBadge';
import { Button, buttonVariants } from '../components/ui/button';
import { Card, CardContent } from '../components/ui/card';
import { Skeleton } from '../components/ui/skeleton';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../components/ui/table';
import { api, errorMessage } from '../lib/api';
import { formatDateTime, formatRupiah } from '../lib/format';
import { scoreTheme } from '../lib/theme';
import type { ApplicationListItem } from '../lib/types';
import { cn } from '../lib/utils';

type StatTone = 'emerald' | 'sky' | 'rose' | 'amber';

const STAT_TONES: Record<StatTone, string> = {
  emerald: 'bg-emerald-50 text-emerald-700',
  sky: 'bg-sky-50 text-sky-700',
  rose: 'bg-rose-50 text-rose-700',
  amber: 'bg-amber-50 text-amber-700',
};

function StatCard({
  label,
  value,
  hint,
  icon: Icon,
  tone,
}: {
  label: string;
  value: number;
  hint: string;
  icon: LucideIcon;
  tone: StatTone;
}) {
  return (
    <Card className="transition-shadow hover:shadow-md">
      <CardContent className="flex items-start gap-3.5 p-5">
        <div className={cn('flex h-10 w-10 shrink-0 items-center justify-center rounded-xl', STAT_TONES[tone])}>
          <Icon className="h-5 w-5" />
        </div>
        <div className="min-w-0">
          <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">{label}</p>
          <p className="mt-0.5 text-2xl font-extrabold leading-tight tracking-tight text-slate-900">{value}</p>
          <p className="mt-0.5 truncate text-[11px] text-muted-foreground">{hint}</p>
        </div>
      </CardContent>
    </Card>
  );
}

function ScoreCell({ app }: { app: ApplicationListItem }) {
  if (app.score === null || app.score === undefined) {
    return <span className="text-xs font-medium text-slate-400">Belum dianalisis</span>;
  }
  const theme = scoreTheme(app.score, 'bpr');
  return (
    <div className="flex items-center gap-2">
      <span
        className={cn(
          'inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border text-sm font-extrabold tabular-nums',
          theme.bg,
          theme.text,
          theme.border,
        )}
      >
        {app.score}
      </span>
      <div className="min-w-0">
        <p className="whitespace-nowrap text-[11px] font-semibold leading-tight text-slate-700">
          {app.category ?? '—'}
        </p>
        {app.high_flag_count > 0 && (
          <span
            className="mt-0.5 inline-flex items-center gap-1 text-[11px] font-bold text-rose-600"
            title={`${app.high_flag_count} temuan risiko tinggi`}
          >
            <ShieldAlert className="h-3.5 w-3.5" />
            {app.high_flag_count} risiko tinggi
          </span>
        )}
      </div>
    </div>
  );
}

/**
 * Agent 2 dashboard: all UMKM credit applications with 3-second polling.
 * New rows flash briefly when they appear while the page is open.
 */
export function DashboardPage() {
  const navigate = useNavigate();

  const query = useQuery({
    queryKey: ['applications'],
    queryFn: api.listApplications,
    refetchInterval: 3000,
  });

  const applications = useMemo(() => query.data?.applications ?? [], [query.data]);
  const applicationsRef = useRef(applications);
  applicationsRef.current = applications;

  const seenRef = useRef<Set<string> | null>(null);
  const timersRef = useRef<Map<string, number>>(new Map());
  const [freshIds, setFreshIds] = useState<Set<string>>(new Set());

  const hasData = Boolean(query.data);
  const idsKey = applications.map((app) => app.id).join('|');

  // Highlight rows that appear after the first successful load (3s polling or reset).
  useEffect(() => {
    if (!hasData) return;
    const current = applicationsRef.current;
    if (seenRef.current === null) {
      seenRef.current = new Set(current.map((app) => app.id));
      return;
    }
    const fresh = current.filter((app) => !seenRef.current?.has(app.id)).map((app) => app.id);
    if (fresh.length === 0) return;
    fresh.forEach((id) => seenRef.current?.add(id));
    setFreshIds((previous) => {
      const next = new Set(previous);
      fresh.forEach((id) => next.add(id));
      return next;
    });
    fresh.forEach((id) => {
      const timer = window.setTimeout(() => {
        setFreshIds((previous) => {
          const next = new Set(previous);
          next.delete(id);
          return next;
        });
        timersRef.current.delete(id);
      }, 2800);
      timersRef.current.set(id, timer);
    });
  }, [hasData, idsKey]);

  useEffect(() => {
    const timers = timersRef.current;
    return () => {
      timers.forEach((timer) => window.clearTimeout(timer));
      timers.clear();
    };
  }, []);

  const stats = useMemo(
    () => ({
      total: applications.length,
      submitted: applications.filter((app) => app.status === 'submitted').length,
      approved: applications.filter((app) => app.status === 'approved').length,
      rejected: applications.filter((app) => app.status === 'rejected').length,
    }),
    [applications],
  );

  const openApplication = (app: ApplicationListItem) => {
    navigate(`/bpr/${app.id}`);
  };

  const showInitialLoading = query.isLoading && !query.data;
  const showInitialError = query.isError && !query.data;

  return (
    <div className="mx-auto w-full max-w-7xl px-4 py-6 sm:px-6 sm:py-8">
      {/* Heading */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-100 px-2.5 py-1 text-[11px] font-bold uppercase tracking-wider text-emerald-800">
            <ShieldCheck className="h-3 w-3" />
            Tampilan BPR
          </span>
          <h1 className="mt-2 text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">
            Dashboard Analis Kredit
          </h1>
          <p className="mt-1 max-w-2xl text-sm leading-relaxed text-muted-foreground">
            Pantau pengajuan UMKM yang masuk dari Pendamping UMKM. Klik baris untuk melihat analisis
            dan menyusun credit memo.
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground">
          <span className="relative flex h-2 w-2">
            <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75" />
            <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-500" />
          </span>
          Diperbarui otomatis setiap 3 detik
        </div>
      </div>

      {/* Stat cards */}
      <div className="mt-6 grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {showInitialLoading ? (
          [0, 1, 2, 3].map((item) => (
            <Card key={item}>
              <CardContent className="flex items-start gap-3.5 p-5">
                <Skeleton className="h-10 w-10 rounded-xl" />
                <div className="flex-1 space-y-2">
                  <Skeleton className="h-3 w-24" />
                  <Skeleton className="h-6 w-10" />
                  <Skeleton className="h-3 w-32" />
                </div>
              </CardContent>
            </Card>
          ))
        ) : (
          <>
            <StatCard
              label="Total Pengajuan"
              value={stats.total}
              hint="Semua pengajuan UMKM"
              icon={FileSearch}
              tone="sky"
            />
            <StatCard
              label="Menunggu Keputusan"
              value={stats.submitted}
              hint="Sudah dikirim, belum diputuskan"
              icon={Clock3}
              tone="amber"
            />
            <StatCard
              label="Disetujui"
              value={stats.approved}
              hint="Diputuskan oleh analis"
              icon={CheckCircle2}
              tone="emerald"
            />
            <StatCard
              label="Ditolak"
              value={stats.rejected}
              hint="Diputuskan oleh analis"
              icon={XCircle}
              tone="rose"
            />
          </>
        )}
      </div>

      {/* Table area */}
      <div className="mt-6">
        {showInitialError ? (
          <Card className="border-rose-200">
            <CardContent className="flex flex-col items-center justify-center px-6 py-12 text-center">
              <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-rose-50 text-rose-600">
                <AlertCircle className="h-6 w-6" />
              </div>
              <h2 className="mt-3 text-base font-bold text-slate-900">Gagal memuat daftar pengajuan</h2>
              <p className="mt-1 max-w-md text-sm text-muted-foreground">{errorMessage(query.error)}</p>
              <Button
                variant="outline"
                className="mt-4"
                onClick={() => void query.refetch()}
                disabled={query.isFetching}
              >
                {query.isFetching ? <RefreshCw className="animate-spin" /> : <RefreshCw />}
                Coba lagi
              </Button>
            </CardContent>
          </Card>
        ) : (
          <Card className="overflow-hidden">
            {query.isError && query.data && (
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-amber-200 bg-amber-50 px-4 py-2.5 text-xs font-medium text-amber-800">
                <span className="flex items-center gap-1.5">
                  <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                  Gagal memperbarui data terbaru: {errorMessage(query.error)}
                </span>
                <button
                  type="button"
                  onClick={() => void query.refetch()}
                  className="font-bold underline underline-offset-2 hover:text-amber-950"
                >
                  Coba lagi
                </button>
              </div>
            )}

            {showInitialLoading ? (
              <div className="space-y-3 p-5">
                {[0, 1, 2, 3].map((row) => (
                  <div key={row} className="flex items-center gap-4">
                    <Skeleton className="h-10 w-10 rounded-full" />
                    <div className="flex-1 space-y-2">
                      <Skeleton className="h-3.5 w-40" />
                      <Skeleton className="h-3 w-28" />
                    </div>
                    <Skeleton className="hidden h-3.5 w-24 sm:block" />
                    <Skeleton className="hidden h-3.5 w-28 md:block" />
                    <Skeleton className="h-6 w-20 rounded-full" />
                  </div>
                ))}
              </div>
            ) : applications.length === 0 ? (
              <div className="flex flex-col items-center justify-center px-6 py-14 text-center">
                <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-emerald-50 text-emerald-700">
                  <Inbox className="h-7 w-7" />
                </div>
                <h2 className="mt-4 text-base font-bold text-slate-900">Belum ada pengajuan</h2>
                <p className="mt-1 max-w-md text-sm leading-relaxed text-muted-foreground">
                  Pengajuan UMKM akan muncul di sini setelah nasabah menyelesaikan percakapan dengan
                  Pendamping UMKM dan mengirim pengajuannya ke BPR.
                </p>
                <Link to="/umkm" className={cn(buttonVariants({ variant: 'default' }), 'mt-5')}>
                  Buka Tampilan UMKM
                </Link>
              </div>
            ) : (
              <Table className="min-w-[920px]">
                <TableHeader>
                  <TableRow>
                    <TableHead>Nama Usaha</TableHead>
                    <TableHead>Jenis Usaha</TableHead>
                    <TableHead>Plafon Diminta</TableHead>
                    <TableHead>Skor</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead>Waktu Masuk</TableHead>
                    <TableHead className="w-10">
                      <span className="sr-only">Buka detail</span>
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {applications.map((app) => {
                    const title = app.business_name ?? app.name;
                    const ownerLine = app.business_name
                      ? [app.name, app.location].filter(Boolean).join(' • ')
                      : app.location ?? '—';
                    const fresh = freshIds.has(app.id);
                    return (
                      <TableRow
                        key={app.id}
                        tabIndex={0}
                        onClick={() => openApplication(app)}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter' || event.key === ' ') {
                            event.preventDefault();
                            openApplication(app);
                          }
                        }}
                        aria-label={`Buka detail pengajuan ${title}`}
                        className={cn(
                          'cursor-pointer focus-visible:bg-emerald-50/60 focus-visible:outline-none',
                          fresh && 'animate-row-flash',
                        )}
                      >
                        <TableCell>
                          <div className="flex items-center gap-3">
                            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-emerald-100 text-sm font-extrabold uppercase text-emerald-800">
                              {title.trim().charAt(0) || '?'}
                            </div>
                            <div className="min-w-0">
                              <p className="font-bold leading-tight text-slate-900">{title}</p>
                              <p className="mt-0.5 text-xs text-muted-foreground">{ownerLine}</p>
                            </div>
                          </div>
                        </TableCell>
                        <TableCell className="whitespace-nowrap text-sm text-slate-700">
                          {app.business_type ?? '—'}
                        </TableCell>
                        <TableCell className="whitespace-nowrap text-sm font-semibold tabular-nums text-slate-900">
                          {formatRupiah(app.requested_amount)}
                        </TableCell>
                        <TableCell>
                          <ScoreCell app={app} />
                        </TableCell>
                        <TableCell>
                          <StatusBadge status={app.status} />
                        </TableCell>
                        <TableCell className="whitespace-nowrap text-xs text-slate-600">
                          {formatDateTime(app.submitted_at ?? app.created_at)}
                        </TableCell>
                        <TableCell>
                          <ChevronRight className="ml-auto h-4 w-4 text-slate-400" />
                        </TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
            )}
          </Card>
        )}
      </div>

      <p className="mt-5 flex items-start justify-center gap-1.5 text-center text-[11px] leading-relaxed text-muted-foreground">
        <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0" />
        Semua skor dan angka dihitung oleh mesin aturan deterministik. AI hanya membantu menjelaskan dan
        menyusun draft.
      </p>
    </div>
  );
}
