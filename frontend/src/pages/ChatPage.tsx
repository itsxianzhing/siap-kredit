import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ChangeEvent,
  type KeyboardEvent,
} from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  AlertCircle,
  Bot,
  CheckCheck,
  ImagePlus,
  Loader2,
  LockKeyhole,
  MessageCircleMore,
  Paperclip,
  RefreshCw,
  SendHorizontal,
  Sparkles,
  X,
} from 'lucide-react';
import { toast } from 'sonner';

import { ReadinessCard } from '../components/ReadinessCard';
import { Button } from '../components/ui/button';
import { Skeleton } from '../components/ui/skeleton';
import { api, errorMessage } from '../lib/api';
import { formatTime } from '../lib/format';
import { getStoredChatApplicant, setStoredChatApplicant } from '../lib/storage';
import type { ChatRequest, Message } from '../lib/types';
import { cn } from '../lib/utils';

const SAMPLE_URL = '/samples/catatan-penjualan.jpg';
const SAMPLE_CAPTION = 'Ini foto catatan penjualan saya.';
const STARTER_MESSAGE = 'Halo, aku mau ajukan pinjaman usaha.';
const MAX_IMAGE_BYTES = 10 * 1024 * 1024;

interface SelectedImage {
  dataUrl: string;
  mime: string;
  name: string;
}

interface PendingMessage {
  text: string;
  imagePreview?: string;
}

function readFileAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') resolve(reader.result);
      else reject(new Error('Foto tidak dapat dibaca.'));
    };
    reader.onerror = () => reject(new Error('Foto tidak dapat dibaca.'));
    reader.readAsDataURL(file);
  });
}

function ChatMessage({ message }: { message: Message }) {
  const isUser = message.role === 'user';
  return (
    <div
      className={cn(
        'flex w-full items-end gap-2 animate-fade-up',
        isUser ? 'justify-end' : 'justify-start',
      )}
    >
      {!isUser && (
        <div className="mb-0.5 hidden h-7 w-7 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white shadow-sm sm:flex">
          <Sparkles className="h-3.5 w-3.5" />
        </div>
      )}
      <div
        className={cn(
          'max-w-[84%] rounded-2xl px-3 py-2 text-sm leading-relaxed shadow-sm',
          isUser
            ? 'chat-bubble-tail-user rounded-br-md bg-[#d9fdd3] text-slate-800'
            : 'chat-bubble-tail-assistant rounded-bl-md border border-slate-100 bg-white text-slate-800',
        )}
      >
        {message.image_url && (
          <a
            href={message.image_url}
            target="_blank"
            rel="noreferrer"
            className="mb-1.5 block overflow-hidden rounded-xl border border-black/5 bg-slate-100"
            title="Buka foto"
          >
            <img
              src={message.image_url}
              alt="Foto catatan usaha"
              className="max-h-56 w-full object-cover"
              loading="lazy"
            />
          </a>
        )}
        {message.content && <p className="whitespace-pre-wrap break-words">{message.content}</p>}
        <div
          className={cn(
            'mt-1 flex items-center justify-end gap-1 text-[10px] leading-none',
            isUser ? 'text-emerald-800/55' : 'text-slate-400',
          )}
        >
          <span>{formatTime(message.created_at)}</span>
          {isUser && <CheckCheck className="h-3 w-3" />}
        </div>
      </div>
    </div>
  );
}

function PendingBubble({ pending }: { pending: PendingMessage }) {
  return (
    <div className="flex w-full justify-end animate-fade-up">
      <div className="chat-bubble-tail-user max-w-[84%] rounded-2xl rounded-br-md bg-[#d9fdd3] px-3 py-2 text-sm leading-relaxed text-slate-800 shadow-sm">
        {pending.imagePreview && (
          <div className="mb-1.5 overflow-hidden rounded-xl border border-black/5 bg-slate-100">
            <img
              src={pending.imagePreview}
              alt="Pratinjau foto yang dikirim"
              className="max-h-56 w-full object-cover"
            />
          </div>
        )}
        {pending.text && <p className="whitespace-pre-wrap break-words">{pending.text}</p>}
        <div className="mt-1 flex items-center justify-end gap-1 text-[10px] leading-none text-emerald-800/60">
          <Loader2 className="h-3 w-3 animate-spin" />
          <span>Mengirim...</span>
        </div>
      </div>
    </div>
  );
}

function TypingIndicator() {
  return (
    <div
      className="flex items-end gap-2"
      role="status"
      aria-live="polite"
      aria-label="Pendamping UMKM sedang mengetik"
    >
      <div className="mb-0.5 hidden h-7 w-7 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white shadow-sm sm:flex">
        <Sparkles className="h-3.5 w-3.5" />
      </div>
      <div className="chat-bubble-tail-assistant flex items-center gap-1 rounded-2xl rounded-bl-md border border-slate-100 bg-white px-4 py-3 shadow-sm">
        {[0, 1, 2].map((dot) => (
          <span
            key={dot}
            className="h-1.5 w-1.5 animate-typing-dot rounded-full bg-slate-400"
            style={{ animationDelay: `${dot * 0.16}s` }}
          />
        ))}
      </div>
    </div>
  );
}

function ChatLoading() {
  return (
    <div className="chat-bg flex-1 space-y-3 overflow-hidden px-3 py-4" aria-label="Memuat percakapan">
      <div className="flex justify-start">
        <Skeleton className="h-12 w-[70%] rounded-2xl rounded-bl-md bg-white/80" />
      </div>
      <div className="flex justify-end">
        <Skeleton className="h-10 w-[55%] rounded-2xl rounded-br-md bg-emerald-100/70" />
      </div>
      <div className="flex justify-start">
        <Skeleton className="h-16 w-[62%] rounded-2xl rounded-bl-md bg-white/80" />
      </div>
      <div className="flex justify-end">
        <Skeleton className="h-10 w-[40%] rounded-2xl rounded-br-md bg-emerald-100/70" />
      </div>
      <p className="pt-2 text-center text-[11px] text-slate-500">Menyiapkan Pendamping UMKM...</p>
    </div>
  );
}

function ChatError({
  title,
  message,
  onRetry,
  retrying,
}: {
  title: string;
  message: string;
  onRetry: () => void;
  retrying: boolean;
}) {
  return (
    <div className="chat-bg flex flex-1 flex-col items-center justify-center px-6 py-8 text-center">
      <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-rose-50 text-rose-600">
        <AlertCircle className="h-6 w-6" />
      </div>
      <h2 className="mt-3 text-sm font-bold text-slate-900">{title}</h2>
      <p className="mt-1 max-w-[260px] text-xs leading-relaxed text-slate-600">{message}</p>
      <Button variant="outline" size="sm" className="mt-4" onClick={onRetry} disabled={retrying}>
        {retrying ? <Loader2 className="animate-spin" /> : <RefreshCw />}
        Coba lagi
      </Button>
    </div>
  );
}

/**
 * Agent 1 "Pendamping UMKM": WhatsApp-style chat with photo upload, scripted/live
 * LLM replies, an inline deterministic readiness card and submit-to-BPR action.
 */
export function ChatPage() {
  const queryClient = useQueryClient();

  const [applicantId, setApplicantId] = useState<string | null>(null);
  const [input, setInput] = useState('');
  const [image, setImage] = useState<SelectedImage | null>(null);
  const [pending, setPending] = useState<PendingMessage | null>(null);
  const [sampleLoading, setSampleLoading] = useState(false);

  const busyRef = useRef(false);
  const activeApplicantRef = useRef<string | null>(null);
  activeApplicantRef.current = applicantId;
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const applicationsQuery = useQuery({
    queryKey: ['applications'],
    queryFn: api.listApplications,
    refetchInterval: 3000,
  });
  const applications = applicationsQuery.data?.applications;

  // Pick the chat applicant once the list is available: stored choice if it
  // still exists, otherwise the newest application (the demo hero, Bu Rina).
  // Re-runs after a demo reset because the seeded UUIDs change.
  useEffect(() => {
    if (!applications || applications.length === 0) return;
    if (applicantId && applications.some((app) => app.applicant_id === applicantId)) return;
    const stored = getStoredChatApplicant();
    const chosen = applications.find((app) => app.applicant_id === stored) ?? applications[0];
    setApplicantId(chosen.applicant_id);
    setStoredChatApplicant(chosen.applicant_id);
  }, [applications, applicantId]);

  const messagesQuery = useQuery({
    queryKey: ['messages', applicantId],
    queryFn: () => api.getMessages(applicantId as string),
    enabled: Boolean(applicantId),
    refetchInterval: 3000,
  });

  const chat = messagesQuery.data;
  const messages = useMemo(() => chat?.messages ?? [], [chat]);
  const readinessCard = chat?.readiness_card ?? null;
  const applicationId = chat?.application_id ?? null;
  const status = chat?.status ?? null;

  const isSending = pending !== null || sampleLoading;
  const chatReady = Boolean(applicantId) && Boolean(chat);

  // Reset composer and in-flight state whenever the active applicant changes.
  useEffect(() => {
    setPending(null);
    setInput('');
    setImage(null);
    setSampleLoading(false);
    busyRef.current = false;
  }, [applicantId]);

  // Auto-scroll the conversation when messages, pending bubble or card change.
  useEffect(() => {
    const timer = window.setTimeout(() => {
      const el = scrollRef.current;
      if (el) el.scrollTo({ top: el.scrollHeight, behavior: 'smooth' });
    }, 60);
    return () => window.clearTimeout(timer);
  }, [messages.length, messages[messages.length - 1]?.id, pending, readinessCard, applicantId]);

  // Grow the textarea with its content (up to ~4 lines).
  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 96)}px`;
  }, [input]);

  const sendMessage = useCallback(
    async (rawText: string, attached: SelectedImage | null, targetApplicantId: string) => {
      if (busyRef.current) return;
      const text = rawText.trim();
      if (!text && !attached) return;

      busyRef.current = true;
      const request: ChatRequest = { applicant_id: targetApplicantId, message: text };
      if (attached) {
        request.image_base64 = attached.dataUrl;
        request.image_mime = attached.mime;
      }

      setPending({ text, imagePreview: attached?.dataUrl });
      setInput('');
      setImage(null);

      try {
        await api.sendChat(request);
        await Promise.all([
          queryClient.invalidateQueries({ queryKey: ['messages', targetApplicantId] }),
          queryClient.invalidateQueries({ queryKey: ['applications'] }),
        ]);
      } catch (error) {
        toast.error('Pesan gagal dikirim', { description: errorMessage(error) });
        // Restore the draft so the user can retry, unless the applicant changed.
        if (activeApplicantRef.current === targetApplicantId) {
          setInput((previous) => (previous ? previous : rawText));
          setImage((previous) => previous ?? attached);
        }
      } finally {
        busyRef.current = false;
        setPending(null);
      }
    },
    [queryClient],
  );

  const handleSend = useCallback(() => {
    if (!applicantId || isSending || !chatReady) return;
    const text = input.trim();
    if (!text && !image) return;
    void sendMessage(text, image, applicantId);
  }, [applicantId, chatReady, image, input, isSending, sendMessage]);

  const handleStarter = useCallback(() => {
    if (!applicantId || isSending || !chatReady) return;
    void sendMessage(STARTER_MESSAGE, null, applicantId);
  }, [applicantId, chatReady, isSending, sendMessage]);

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Enter' && !event.shiftKey) {
      if (event.nativeEvent.isComposing) return;
      event.preventDefault();
      handleSend();
    }
  };

  const handleFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      toast.error('File tidak didukung', { description: 'Pilih file foto (JPG, PNG, atau WEBP) ya.' });
      return;
    }
    if (file.size > MAX_IMAGE_BYTES) {
      toast.error('Ukuran foto terlalu besar', { description: 'Maksimal 10 MB ya.' });
      return;
    }
    readFileAsDataUrl(file)
      .then((dataUrl) => {
        setImage({ dataUrl, mime: file.type || 'image/jpeg', name: file.name });
      })
      .catch(() => {
        toast.error('Foto tidak dapat dibaca', { description: 'Coba pilih foto lain ya.' });
      });
  };

  const handleSample = async () => {
    if (!applicantId || isSending || !chatReady) return;
    setSampleLoading(true);
    try {
      const response = await fetch(SAMPLE_URL);
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const blob = await response.blob();
      const dataUrl = await readFileAsDataUrl(blob);
      const mime = blob.type && blob.type.startsWith('image/') ? blob.type : 'image/jpeg';
      setSampleLoading(false);
      await sendMessage(SAMPLE_CAPTION, { dataUrl, mime, name: 'catatan-penjualan.jpg' }, applicantId);
    } catch (error) {
      console.error('Gagal memuat foto contoh:', error);
      setSampleLoading(false);
      toast.error('Foto contoh tidak dapat dimuat', {
        description: 'Pastikan server berjalan dan coba lagi.',
      });
    }
  };

  const composerDisabled = !chatReady || isSending;
  const chatError = messagesQuery.isError && !chat
    ? errorMessage(messagesQuery.error)
    : applicationsQuery.isError
      ? errorMessage(applicationsQuery.error)
      : null;

  return (
    <div className="flex flex-1 justify-center bg-gradient-to-b from-emerald-50/70 via-background to-background px-2 py-3 sm:px-4 sm:py-5">
      <div className="flex h-[calc(100dvh-5.5rem)] max-h-[840px] min-h-[480px] w-full max-w-[404px] flex-col overflow-hidden rounded-[1.75rem] border-[5px] border-slate-900 bg-white shadow-2xl shadow-emerald-950/20 sm:h-[calc(100dvh-6.5rem)] sm:rounded-[2rem] sm:border-[6px]">
        {/* WhatsApp-style chat header */}
        <header className="flex h-16 shrink-0 items-center gap-3 bg-gradient-to-r from-emerald-800 to-emerald-700 px-3.5 text-white">
          <div className="relative shrink-0">
            <div className="flex h-10 w-10 items-center justify-center rounded-full bg-white/15 ring-2 ring-white/20">
              <Bot className="h-5 w-5" />
            </div>
            <span className="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full border-2 border-emerald-700 bg-lime-400" />
          </div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-sm font-bold leading-tight">SiapKredit Pendamping</p>
            <p className="truncate text-[11px] text-emerald-50/85">Pendamping UMKM • online</p>
          </div>
          <Sparkles className="h-4 w-4 shrink-0 text-emerald-100/70" aria-hidden="true" />
        </header>

        {/* Body states */}
        {applicationsQuery.isError && !applications ? (
          <ChatError
            title="Tidak dapat memuat data nasabah"
            message={errorMessage(applicationsQuery.error)}
            onRetry={() => void applicationsQuery.refetch()}
            retrying={applicationsQuery.isFetching}
          />
        ) : applicationsQuery.isSuccess && applications && applications.length === 0 ? (
          <ChatError
            title="Belum ada data nasabah"
            message="Data demo belum tersedia. Tekan tombol Reset demo di pojok kanan atas, lalu coba lagi."
            onRetry={() => void applicationsQuery.refetch()}
            retrying={applicationsQuery.isFetching}
          />
        ) : !applicantId || messagesQuery.isLoading ? (
          <ChatLoading />
        ) : messagesQuery.isError && !chat ? (
          <ChatError
            title="Percakapan belum bisa dimuat"
            message={errorMessage(messagesQuery.error)}
            onRetry={() => void messagesQuery.refetch()}
            retrying={messagesQuery.isFetching}
          />
        ) : (
          <div ref={scrollRef} className="scrollbar-slim chat-bg flex-1 overflow-y-auto px-3 py-4">
            <div className="flex flex-col gap-2.5 pb-4">
              <div className="mx-auto mb-1 flex items-center gap-1.5 rounded-full bg-white/75 px-3 py-1 text-[10px] font-medium text-slate-500 shadow-sm backdrop-blur">
                <LockKeyhole className="h-3 w-3" />
                Percakapan dengan Pendamping UMKM
              </div>

              {messages.length === 0 && !pending && !readinessCard && (
                <div className="flex flex-col items-center px-4 pb-2 pt-5 text-center animate-fade-up">
                  <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-white text-emerald-700 shadow-sm ring-1 ring-emerald-100">
                    <Sparkles className="h-6 w-6" />
                  </div>
                  <h2 className="mt-3 text-base font-bold text-slate-900">
                    Halo! Aku Pendamping UMKM-mu
                  </h2>
                  <p className="mt-1.5 max-w-[280px] text-xs leading-relaxed text-slate-600">
                    Ceritakan usaha dan kebutuhan modalmu, atau kirim foto catatan penjualan. Aku bantu
                    hitung kesiapan kreditmu dengan angka yang jelas.
                  </p>
                  <button
                    type="button"
                    onClick={handleStarter}
                    disabled={composerDisabled}
                    className="mt-4 inline-flex items-center gap-2 rounded-full bg-emerald-600 px-4 py-2 text-xs font-semibold text-white shadow-sm transition-colors hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-600 focus-visible:ring-offset-2 disabled:opacity-50"
                  >
                    <MessageCircleMore className="h-3.5 w-3.5" />
                    Mulai cerita usahaku
                  </button>
                  <p className="mt-2 text-[10px] leading-relaxed text-slate-500">
                    Contoh: “Omzet harian saya sekitar 900 ribu, usaha sudah jalan 2 tahun.”
                  </p>
                </div>
              )}

              {messages.map((message) => (
                <ChatMessage key={message.id} message={message} />
              ))}

              {readinessCard && applicationId && applicantId && (
                <ReadinessCard
                  card={readinessCard}
                  applicationId={applicationId}
                  applicantId={applicantId}
                  status={status}
                />
              )}

              {pending && <PendingBubble pending={pending} />}
              {pending && <TypingIndicator />}
            </div>
          </div>
        )}

        {chatError && chat && (
          <div className="flex items-center justify-center gap-1.5 border-t border-amber-200 bg-amber-50 px-3 py-1.5 text-[10px] font-medium text-amber-800">
            <AlertCircle className="h-3 w-3 shrink-0" />
            Koneksi terputus sebentar — mencoba menyambung ulang...
          </div>
        )}

        {/* Composer */}
        <footer className="safe-bottom shrink-0 border-t border-slate-200/80 bg-[#f0f2f5] px-2.5 pb-2.5 pt-2">
          <div className="mb-2 flex items-center gap-2 px-1">
            <button
              type="button"
              onClick={() => void handleSample()}
              disabled={composerDisabled}
              className="inline-flex items-center gap-1.5 rounded-full border border-emerald-200 bg-white px-2.5 py-1 text-[11px] font-semibold text-emerald-800 shadow-sm transition-colors hover:bg-emerald-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {sampleLoading ? (
                <Loader2 className="h-3 w-3 animate-spin" />
              ) : (
                <ImagePlus className="h-3 w-3" />
              )}
              Pakai foto contoh
            </button>
            <span className="truncate text-[10px] text-slate-500">
              Catatan penjualan Dapur Bu Rina
            </span>
          </div>

          <div className="flex items-end gap-2">
            <div className="min-w-0 flex-1 rounded-2xl border border-slate-200 bg-white px-2 py-1.5 shadow-sm transition-colors focus-within:border-emerald-400 focus-within:ring-2 focus-within:ring-emerald-500/15">
              {image && (
                <div className="mb-1 flex items-center gap-2 rounded-xl bg-emerald-50/80 p-1.5">
                  <img
                    src={image.dataUrl}
                    alt="Pratinjau foto"
                    className="h-12 w-12 rounded-lg object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[11px] font-semibold text-slate-700">{image.name}</p>
                    <p className="text-[10px] text-slate-500">Siap dikirim bersama pesan</p>
                  </div>
                  <button
                    type="button"
                    aria-label="Hapus foto"
                    onClick={() => setImage(null)}
                    disabled={isSending}
                    className="rounded-full p-1 text-slate-500 transition-colors hover:bg-white hover:text-rose-600 disabled:opacity-40"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              )}
              <div className="flex items-end gap-1">
                <input
                  ref={fileInputRef}
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={handleFileChange}
                />
                <button
                  type="button"
                  aria-label="Lampirkan foto"
                  title="Lampirkan foto"
                  onClick={() => fileInputRef.current?.click()}
                  disabled={composerDisabled}
                  className="flex h-9 w-8 shrink-0 items-center justify-center rounded-full text-slate-500 transition-colors hover:bg-slate-100 hover:text-emerald-700 disabled:opacity-40"
                >
                  <Paperclip className="h-4 w-4" />
                </button>
                <textarea
                  ref={textareaRef}
                  rows={1}
                  value={input}
                  onChange={(event) => setInput(event.target.value)}
                  onKeyDown={handleKeyDown}
                  placeholder="Tulis pesan..."
                  disabled={composerDisabled}
                  aria-label="Tulis pesan untuk Pendamping UMKM"
                  className="scrollbar-slim max-h-24 min-h-[36px] flex-1 resize-none bg-transparent py-2 text-sm leading-5 text-slate-800 outline-none placeholder:text-slate-400 disabled:opacity-60"
                />
              </div>
            </div>
            <Button
              size="icon"
              aria-label="Kirim pesan"
              onClick={handleSend}
              disabled={composerDisabled || (!input.trim() && !image)}
              className="h-11 w-11 shrink-0 rounded-full shadow-sm"
            >
              {isSending ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <SendHorizontal className="h-4 w-4" />
              )}
            </Button>
          </div>
        </footer>
      </div>
    </div>
  );
}
