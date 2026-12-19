import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  FileText,
  Info,
  Loader2,
  PencilLine,
  RefreshCw,
  Scale,
  Undo2,
  XCircle,
} from 'lucide-react';
import { Link, useParams } from 'react-router-dom';
import { toast } from 'sonner';

import { StatusBadge } from '../components/StatusBadge';
import { Badge } from '../components/ui/badge';
import { Button, buttonVariants } from '../components/ui/button';
import { Card, CardContent } from '../components/ui/card';
import { Skeleton } from '../components/ui/skeleton';
import { Textarea } from '../components/ui/textarea';
import { api, errorMessage } from '../lib/api';
import { formatDateTime, formatRupiah, formatTime } from '../lib/format';
import type { ApplicationDetail, Decision, MemoDocument, MemoSection, PatchMemoRequest } from '../lib/types';
import { cn } from '../lib/utils';

const DISCLAIMER = 'Draft dibuat oleh AI. Keputusan akhir ada pada analis kredit.';
const REASON_ERROR = 'Alasan keputusan wajib diisi.';

interface SavePayload {
  serialized: string;
  body: PatchMemoRequest;
}

function buildPayload(memo: MemoDocument, drafts: Record<string, string>, note: string): SavePayload {
  const sections = memo.sections.map((section) => ({
    key: section.key,
    content: drafts[section.key] ?? '',
  }));
  const body: PatchMemoRequest = { sections, analyst_note: note };
  return { serialized: JSON.stringify(body), body };
}

function InfoItem({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div>
      <dt className="text-[10px] font-bold uppercase tracking-wider text-slate-400">{label}</dt>
      <dd className="mt-0.5 text-xs font-medium text-slate-800">{value}</dd>
    </div>
  );
}

function AutoResizeTextarea({
  value,
  onChange,
  onBlur,
  ariaLabel,
}: {
  value: string;
  onChange: (value: string) => void;
  onBlur: () => void;
  ariaLabel: string;
}) {
  const ref = useRef<HTMLTextAreaElement | null>(null);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.max(el.scrollHeight, 48)}px`;
  }, [value]);

  return (
    <textarea
      ref={ref}
      rows={1}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onBlur={onBlur}
      aria-label={ariaLabel}
      spellCheck={false}
      className="-mx-2 mt-1.5 block w-[calc(100%+1rem)] resize-none overflow-hidden rounded-lg border border-transparent bg-transparent px-2 py-1.5 font-serif text-[15px] leading-7 text-slate-800 outline-none transition-colors hover:border-slate-200 focus:border-emerald-300 focus:bg-emerald-50/30 focus:ring-2 focus:ring-emerald-500/15"
    />
  );
}

/**
 * Editable AI credit memo + human approval panel. Edits autosave to the
 * backend (debounced + on blur); the approve/reject action requires a written
 * reason and is always performed by the human analyst, never by the AI.
 */
export function MemoPage() {
  const { id } = useParams<{ id: string }>();
  const applicationId = id ?? '';
  const queryClient = useQueryClient();

  const query = useQuery({
    queryKey: ['application', applicationId],
    queryFn: () => api.getApplication(applicationId),
    enabled: Boolean(applicationId),
    refetchOnWindowFocus: false,
  });

  const detail = query.data;
  const application = detail?.application ?? null;
  const applicant = detail?.applicant ?? null;
  const memo = application?.memo ?? null;
  const generatedAt = memo?.generated_at ?? null;

  // Local editable copy of the memo (hydrated once when a memo becomes available).
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [note, setNote] = useState('');
  const [hydrated, setHydrated] = useState(false);
  const hydratedRef = useRef(false);
  const hydratedForMemoRef = useRef<string | null>(null);

  const [saveState, setSaveState] = useState<'idle' | 'saving' | 'saved' | 'error'>('idle');
  const [savedAt, setSavedAt] = useState<Date | null>(null);
  const lastSavedRef = useRef('');
  const savingRef = useRef(false);
  const latestPayloadRef = useRef<SavePayload | null>(null);
  const latestSerializedRef = useRef('');

  // Human approval state.
  const [reason, setReason] = useState('');
  const [reasonError, setReasonError] = useState(false);
  const reasonRef = useRef<HTMLTextAreaElement | null>(null);

  // Hydrate local fields when the memo first appears (or if it is replaced by a
  // genuinely different document, e.g. regenerated with a new generated_at).
  useEffect(() => {
    if (!memo) {
      hydratedRef.current = false;
      hydratedForMemoRef.current = null;
      setHydrated(false);
      setDrafts({});
      setNote('');
      setSaveState('idle');
      setSavedAt(null);
      lastSavedRef.current = '';
      return;
    }
    if (hydratedRef.current && hydratedForMemoRef.current === memo.generated_at) return;
    hydratedRef.current = true;
    hydratedForMemoRef.current = memo.generated_at;

    const initialDrafts: Record<string, string> = {};
    memo.sections.forEach((section) => {
      initialDrafts[section.key] = section.content;
    });
    const initialNote = application?.analyst_note ?? '';
    const initial = buildPayload(memo, initialDrafts, initialNote);

    lastSavedRef.current = initial.serialized;
    latestPayloadRef.current = initial;
    latestSerializedRef.current = initial.serialized;
    setDrafts(initialDrafts);
    setNote(initialNote);
    setSaveState('idle');
    setSavedAt(null);
    setHydrated(true);
  }, [memo, application?.analyst_note, generatedAt]);

  const payload = useMemo(() => {
    if (!memo) return null;
    return buildPayload(memo, drafts, note);
  }, [memo, drafts, note]);

  latestPayloadRef.current = payload;
  latestSerializedRef.current = payload?.serialized ?? '';

  const flushSave = useCallback(async () => {
    if (savingRef.current) return;
    const current = latestPayloadRef.current;
    if (!current || !applicationId) return;
    if (current.serialized === lastSavedRef.current) return;

    savingRef.current = true;
    setSaveState('saving');
    let pending: SavePayload | null = current;
    try {
      // Keep saving until the latest local edit is persisted: edits made while a
      // request is in flight are picked up by the next loop iteration.
      while (pending && pending.serialized !== lastSavedRef.current) {
        const saved = pending;
        const response = await api.patchMemo(applicationId, saved.body);
        lastSavedRef.current = saved.serialized;
        setSavedAt(new Date());
        queryClient.setQueryData<ApplicationDetail>(['application', applicationId], (previous) =>
          previous
            ? {
                ...previous,
                application: {
                  ...previous.application,
                  memo: response.memo,
                  analyst_note: response.analyst_note,
                },
              }
            : previous,
        );
        pending = latestPayloadRef.current;
      }
      setSaveState('saved');
    } catch (error) {
      setSaveState('error');
      toast.error('Gagal menyimpan perubahan memo', {
        id: 'memo-save-error',
        description: errorMessage(error),
      });
    } finally {
      savingRef.current = false;
    }
  }, [applicationId, queryClient]);

  // Debounced autosave (~800 ms after the last keystroke).
  useEffect(() => {
    if (!hydrated || !memo || !payload) return;
    if (payload.serialized === lastSavedRef.current) return;
    const timer = window.setTimeout(() => {
      void flushSave();
    }, 800);
    return () => window.clearTimeout(timer);
  }, [payload, hydrated, memo, flushSave]);

  // If the user leaves the page with unsaved edits, flush them on unmount.
  useEffect(
    () => () => {
      const current = latestPayloadRef.current;
      if (!current || !applicationId) return;
      if (savingRef.current) return;
      if (current.serialized === lastSavedRef.current) return;
      void api.patchMemo(applicationId, current.body).catch(() => undefined);
    },
    [applicationId],
  );

  const generate = useMutation({
    mutationFn: () => api.generateMemo(applicationId),
    onSuccess: (response) => {
      queryClient.setQueryData<ApplicationDetail>(['application', applicationId], (previous) =>
        previous
          ? { ...previous, application: { ...previous.application, memo: response.memo } }
          : previous,
      );
      void queryClient.invalidateQueries({ queryKey: ['applications'] });
      toast.success('Credit memo berhasil disusun', {
        description: 'Silakan tinjau dan edit setiap bagian sebelum mengambil keputusan.',
      });
    },
    onError: (error) => {
      toast.error('Gagal menyusun credit memo', { description: errorMessage(error) });
    },
  });

  const decide = useMutation({
    mutationFn: (input: { decision: Decision; reason: string; analyst_note: string }) =>
      api.decideApplication(applicationId, input),
    onSuccess: (response, variables) => {
      queryClient.setQueryData<ApplicationDetail>(['application', applicationId], (previous) =>
        previous ? { ...previous, application: response.application } : previous,
      );
      void queryClient.invalidateQueries({ queryKey: ['applications'] });
      toast.success(
        variables.decision === 'approved' ? 'Pengajuan disetujui' : 'Pengajuan ditolak',
        { description: 'Keputusan analis sudah tercatat dan tercermin di dashboard.' },
      );
    },
    onError: (error) => {
      toast.error('Keputusan gagal disimpan', { description: errorMessage(error) });
    },
  });

  const isSectionEdited = useCallback(
    (section: MemoSection) => (drafts[section.key] ?? '').trim() !== section.original_content.trim(),
    [drafts],
  );

  const anyEdited = memo ? memo.sections.some((section) => isSectionEdited(section)) : false;

  const resetSection = (section: MemoSection) => {
    setDrafts((previous) => ({ ...previous, [section.key]: section.original_content }));
  };

  const submitDecision = (next: Decision) => {
    if (!reason.trim()) {
      setReasonError(true);
      reasonRef.current?.focus();
      return;
    }
    setReasonError(false);
    decide.mutate({ decision: next, reason: reason.trim(), analyst_note: note });
  };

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

  if (query.isLoading && !query.data) {
    return (
      <div className="mx-auto w-full max-w-5xl space-y-5 px-4 py-6 sm:px-6 sm:py-8">
        <Skeleton className="h-4 w-48" />
        <Skeleton className="h-8 w-56" />
        <Skeleton className="h-14 w-full rounded-xl" />
        <div className="mx-auto max-w-4xl space-y-5 rounded-2xl border bg-white p-8">
          <Skeleton className="mx-auto h-7 w-72" />
          <Skeleton className="h-4 w-full" />
          <Skeleton className="h-4 w-2/3" />
          <Skeleton className="mt-8 h-5 w-44" />
          <Skeleton className="h-20 w-full" />
          <Skeleton className="h-5 w-52" />
          <Skeleton className="h-24 w-full" />
        </div>
      </div>
    );
  }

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
            <h1 className="mt-3 text-lg font-bold text-slate-900">Credit memo tidak dapat dimuat</h1>
            <p className="mt-1 max-w-md text-sm leading-relaxed text-muted-foreground">
              {errorMessage(query.error)}
            </p>
            <div className="mt-5 flex flex-wrap justify-center gap-2">
              <Button variant="outline" onClick={() => void query.refetch()} disabled={query.isFetching}>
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

  if (!detail || !application || !applicant) return null;

  const noTransactions = detail.finance.transaction_count === 0;
  const panelDisabled = decide.isPending || application.status === 'draft';

  return (
    <div className="mx-auto w-full max-w-5xl px-4 py-6 pb-[24rem] sm:px-6 sm:py-8 md:pb-56">
      <Link
        to={`/bpr/${applicationId}`}
        className="inline-flex items-center gap-1.5 text-sm font-semibold text-slate-600 transition-colors hover:text-emerald-700"
      >
        <ArrowLeft className="h-4 w-4" />
        Kembali ke Detail Pengajuan
      </Link>

      {/* Heading + save status */}
      <div className="mt-3 flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div>
          <h1 className="text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">Credit Memo</h1>
          <p className="mt-1 text-sm leading-relaxed text-muted-foreground">
            Draft memorandum analisis kredit yang dapat diedit langsung oleh analis.
          </p>
        </div>
        {memo && (
          <div className="flex flex-wrap items-center gap-2 sm:justify-end">
            {anyEdited && (
              <Badge variant="warning" className="px-2.5 py-1">
                <PencilLine />
                Diedit analis
              </Badge>
            )}
            {saveState === 'saving' && (
              <span className="inline-flex items-center gap-1.5 text-xs font-medium text-amber-700">
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                Menyimpan...
              </span>
            )}
            {saveState === 'saved' && (
              <span className="inline-flex items-center gap-1.5 text-xs font-medium text-emerald-700">
                <CheckCircle2 className="h-3.5 w-3.5" />
                Tersimpan{savedAt ? ` ${formatTime(savedAt)}` : ''}
              </span>
            )}
            {saveState === 'error' && (
              <button
                type="button"
                onClick={() => void flushSave()}
                className="inline-flex items-center gap-1.5 rounded-full border border-rose-200 bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 transition-colors hover:bg-rose-100"
              >
                <AlertCircle className="h-3.5 w-3.5" />
                Gagal menyimpan — coba lagi
              </button>
            )}
            {saveState === 'idle' && (
              <span className="text-xs text-muted-foreground">Perubahan tersimpan otomatis</span>
            )}
          </div>
        )}
      </div>

      {/* Visible disclaimer */}
      <div className="mt-4 flex items-start gap-2 rounded-xl border border-amber-200 bg-amber-50/70 px-3.5 py-2.5 text-xs leading-relaxed text-amber-900">
        <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600" />
        <span>
          <span className="font-bold">{memo?.disclaimer ?? DISCLAIMER}</span> Semua angka berasal dari mesin
          analisis deterministik; analis tetap dapat mengubah redaksi sebelum memutuskan.
        </span>
      </div>

      {!memo ? (
        <Card className="mx-auto mt-6 max-w-2xl border-dashed">
          <CardContent className="flex flex-col items-center px-6 py-12 text-center">
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-emerald-50 text-emerald-700">
              <FileText className="h-7 w-7" />
            </div>
            <h2 className="mt-4 text-lg font-bold text-slate-900">Credit memo belum disusun</h2>
            <p className="mt-1.5 max-w-md text-sm leading-relaxed text-muted-foreground">
              {noTransactions
                ? 'Belum ada data transaksi untuk menyusun memo. Minta nasabah melengkapi catatan usaha lewat Pendamping UMKM terlebih dahulu.'
                : 'Susun draft memorandum analisis kredit dari hasil analisis deterministik dan narasi AI. Setelah dibuat, memo dapat diedit bagian per bagian sebelum keputusan diambil.'}
            </p>
            <Button
              className="mt-5"
              onClick={() => generate.mutate()}
              disabled={generate.isPending || noTransactions}
            >
              {generate.isPending ? (
                <>
                  <Loader2 className="animate-spin" />
                  Menyusun memo...
                </>
              ) : (
                <>
                  <FileText />
                  Generate Credit Memo
                </>
              )}
            </Button>
            {generate.isPending && (
              <div className="mt-6 w-full max-w-md space-y-2.5 text-left" aria-hidden="true">
                <Skeleton className="h-4 w-full" />
                <Skeleton className="h-4 w-11/12" />
                <Skeleton className="h-4 w-4/5" />
                <Skeleton className="h-4 w-2/3" />
              </div>
            )}
            {noTransactions && (
              <Link
                to={`/bpr/${applicationId}`}
                className="mt-4 text-xs font-semibold text-emerald-700 underline underline-offset-2 hover:text-emerald-800"
              >
                Kembali ke detail pengajuan
              </Link>
            )}
          </CardContent>
        </Card>
      ) : (
        <article className="mx-auto mt-5 max-w-4xl overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-lg shadow-slate-900/5">
          {/* Letterhead */}
          <div className="border-b-2 border-slate-800 px-6 pb-5 pt-7 sm:px-10">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">
              <span>BPR Mitra UMKM • Unit Analis Kredit</span>
              <Badge variant={memo.source === 'ai' ? 'success' : 'muted'}>
                {memo.source === 'ai'
                  ? 'Sumber: AI'
                  : memo.source === 'scripted'
                    ? 'Sumber: skrip demo'
                    : `Sumber: ${memo.source}`}
              </Badge>
            </div>
            <h2 className="mt-3 text-center font-serif text-2xl font-bold tracking-wide text-slate-900 sm:text-[28px]">
              MEMORANDUM ANALISIS KREDIT
            </h2>
            <p className="mt-1 text-center text-xs italic text-slate-500">
              Dokumen internal — draft untuk ditinjau analis kredit
            </p>

            <dl className="mt-5 grid gap-x-6 gap-y-3 border-t border-slate-200 pt-4 sm:grid-cols-3">
              <InfoItem
                label="Nasabah"
                value={`${applicant.name}${applicant.business_name ? ` — ${applicant.business_name}` : ''}`}
              />
              <InfoItem label="Jenis Usaha" value={applicant.business_type ?? '—'} />
              <InfoItem label="Lokasi" value={applicant.location ?? '—'} />
              <InfoItem label="Plafon Diajukan" value={formatRupiah(applicant.requested_amount)} />
              <InfoItem
                label="Skor Kelayakan"
                value={application.score !== null ? `${application.score} / 100` : 'Belum dianalisis'}
              />
              <InfoItem label="Status Pengajuan" value={<StatusBadge status={application.status} />} />
            </dl>
          </div>

          {/* Editable sections */}
          <div className="space-y-7 px-6 py-7 sm:px-10 sm:py-8">
            {memo.sections.map((section, index) => {
              const edited = isSectionEdited(section);
              const value = drafts[section.key] ?? '';
              return (
                <section key={section.key}>
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 pb-1.5">
                    <h3 className="flex items-baseline gap-2 font-serif text-lg font-bold text-slate-900">
                      <span className="text-sm font-semibold text-slate-400">
                        {String(index + 1).padStart(2, '0')}.
                      </span>
                      {section.title}
                    </h3>
                    {edited && (
                      <div className="flex items-center gap-1.5">
                        <Badge variant="warning">
                          <PencilLine />
                          Diedit analis
                        </Badge>
                        <button
                          type="button"
                          onClick={() => resetSection(section)}
                          title="Kembalikan ke teks draft awal"
                          className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium text-slate-500 transition-colors hover:bg-slate-100 hover:text-slate-800"
                        >
                          <Undo2 className="h-3 w-3" />
                          Pakai teks awal
                        </button>
                      </div>
                    )}
                  </div>
                  <AutoResizeTextarea
                    value={value}
                    onChange={(next) =>
                      setDrafts((previous) => ({ ...previous, [section.key]: next }))
                    }
                    onBlur={() => void flushSave()}
                    ariaLabel={`Bagian ${section.title}`}
                  />
                </section>
              );
            })}
          </div>

          <div className="border-t border-slate-200 bg-slate-50/70 px-6 py-4 text-[11px] leading-relaxed text-slate-500 sm:px-10">
            <div className="flex flex-col gap-1 sm:flex-row sm:items-center sm:justify-between">
              <span>
                Dibuat {formatDateTime(memo.generated_at)} • Diperbarui{' '}
                {formatDateTime(memo.updated_at)}
              </span>
              <span className="italic">{memo.disclaimer}</span>
            </div>
          </div>
        </article>
      )}

      {/* Sticky human approval panel */}
      {memo && (
        <div className="safe-bottom fixed inset-x-0 bottom-0 z-30 border-t border-slate-200 bg-white/95 shadow-[0_-10px_30px_rgba(15,23,42,0.10)] backdrop-blur supports-[backdrop-filter]:bg-white/90">
          <div className="mx-auto w-full max-w-5xl px-4 py-3 sm:px-6">
            <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
              <div className="flex flex-wrap items-center gap-2">
                <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-emerald-100 text-emerald-700">
                  <Scale className="h-4 w-4" />
                </span>
                <h2 className="text-sm font-bold text-slate-900">Keputusan Analis Kredit</h2>
                <Badge variant="outline" className="border-emerald-200 bg-emerald-50 text-emerald-700">
                  Human approval
                </Badge>
              </div>
              {application.decided_at && application.decision_reason ? (
                <div className="flex min-w-0 flex-wrap items-center gap-2 text-xs text-slate-600">
                  <StatusBadge status={application.status} />
                  <span
                    className="max-w-[340px] truncate"
                    title={application.decision_reason}
                  >
                    “{application.decision_reason}”
                  </span>
                  <span className="whitespace-nowrap text-muted-foreground">
                    {formatDateTime(application.decided_at)}
                  </span>
                </div>
              ) : (
                <span className="text-xs text-muted-foreground">
                  AI hanya menyusun draft — keputusan akhir ada di tangan analis.
                </span>
              )}
            </div>

            {application.status === 'draft' && (
              <p className="mt-2 flex items-start gap-1.5 rounded-lg border border-sky-200 bg-sky-50 px-2.5 py-1.5 text-[11px] leading-relaxed text-sky-900">
                <Info className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                Pengajuan masih berstatus draft. Minta nasabah mengirim pengajuan ke BPR terlebih dahulu
                sebelum keputusan dapat disimpan.
              </p>
            )}

            <div className="mt-2.5 grid gap-2.5 md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto]">
              <div>
                <label
                  htmlFor="analyst-note"
                  className="flex flex-wrap items-center justify-between gap-x-2 text-[11px] font-semibold text-slate-600"
                >
                  <span>Catatan analis</span>
                  <span className="font-normal text-muted-foreground">opsional • tersimpan otomatis</span>
                </label>
                <Textarea
                  id="analyst-note"
                  rows={2}
                  value={note}
                  onChange={(event) => setNote(event.target.value)}
                  onBlur={() => void flushSave()}
                  placeholder="Catatan internal analis untuk berkas pengajuan..."
                  disabled={decide.isPending}
                  className="mt-1 min-h-[58px] resize-none text-xs leading-relaxed"
                />
              </div>

              <div>
                <label htmlFor="decision-reason" className="text-[11px] font-semibold text-slate-600">
                  Alasan keputusan <span className="text-rose-600">*</span>
                </label>
                <Textarea
                  id="decision-reason"
                  ref={reasonRef}
                  rows={2}
                  value={reason}
                  onChange={(event) => {
                    setReason(event.target.value);
                    if (reasonError && event.target.value.trim()) setReasonError(false);
                  }}
                  placeholder="Tuliskan pertimbangan keputusan..."
                  disabled={decide.isPending}
                  aria-invalid={reasonError}
                  aria-describedby={reasonError ? 'decision-reason-error' : undefined}
                  className={cn(
                    'mt-1 min-h-[58px] resize-none text-xs leading-relaxed',
                    reasonError &&
                      'animate-shake border-rose-400 focus-visible:border-rose-400 focus-visible:ring-rose-500/20',
                  )}
                />
                {reasonError && (
                  <p id="decision-reason-error" role="alert" className="mt-1 text-[11px] font-medium text-rose-600">
                    {REASON_ERROR}
                  </p>
                )}
              </div>

              <div className="flex items-stretch gap-2 md:flex-col md:justify-end">
                <Button
                  onClick={() => submitDecision('approved')}
                  disabled={panelDisabled}
                  className="flex-1 md:w-[124px] md:flex-none"
                >
                  {decide.isPending && decide.variables?.decision === 'approved' ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <CheckCircle2 />
                  )}
                  Setujui
                </Button>
                <Button
                  variant="destructive"
                  onClick={() => submitDecision('rejected')}
                  disabled={panelDisabled}
                  className="flex-1 md:w-[124px] md:flex-none"
                >
                  {decide.isPending && decide.variables?.decision === 'rejected' ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <XCircle />
                  )}
                  Tolak
                </Button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
