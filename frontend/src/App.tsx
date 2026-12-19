import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Compass, MessageCircleMore, ShieldCheck } from 'lucide-react';
import { BrowserRouter, Link, Navigate, Route, Routes } from 'react-router-dom';
import { Toaster } from 'sonner';

import { AppShell } from './components/AppShell';
import { ErrorBoundary } from './components/ErrorBoundary';
import { buttonVariants } from './components/ui/button';
import { cn } from './lib/utils';
import { ChatPage } from './pages/ChatPage';
import { DashboardPage } from './pages/DashboardPage';
import { DetailPage } from './pages/DetailPage';
import { MemoPage } from './pages/MemoPage';

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: false,
    },
  },
});

function NotFoundPage() {
  return (
    <div className="mx-auto flex w-full max-w-2xl flex-1 flex-col items-center justify-center px-4 py-16 text-center">
      <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-emerald-50 text-emerald-700">
        <Compass className="h-8 w-8" />
      </div>
      <p className="mt-5 text-xs font-bold uppercase tracking-[0.2em] text-emerald-700">404</p>
      <h1 className="mt-1 text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">
        Halaman tidak ditemukan
      </h1>
      <p className="mt-2 max-w-md text-sm leading-relaxed text-muted-foreground">
        Sepertinya halaman yang kamu cari sudah pindah atau alamatnya keliru. Pilih salah satu tampilan di
        bawah ini untuk melanjutkan demo.
      </p>
      <div className="mt-6 flex flex-wrap justify-center gap-2.5">
        <Link to="/umkm" className={cn(buttonVariants({ variant: 'default' }), 'gap-2')}>
          <MessageCircleMore className="h-4 w-4" />
          Tampilan UMKM
        </Link>
        <Link to="/bpr" className={cn(buttonVariants({ variant: 'outline' }), 'gap-2')}>
          <ShieldCheck className="h-4 w-4" />
          Tampilan BPR
        </Link>
      </div>
    </div>
  );
}

function AppRoutes() {
  return (
    <Routes>
      <Route element={<AppShell />}>
        <Route path="/" element={<Navigate to="/umkm" replace />} />
        <Route path="/umkm" element={<ChatPage />} />
        <Route path="/bpr" element={<DashboardPage />} />
        <Route path="/bpr/:id" element={<DetailPage />} />
        <Route path="/bpr/:id/memo" element={<MemoPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Routes>
  );
}

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <BrowserRouter>
        <ErrorBoundary>
          <AppRoutes />
        </ErrorBoundary>
        <Toaster position="top-center" richColors closeButton />
      </BrowserRouter>
    </QueryClientProvider>
  );
}
