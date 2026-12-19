import { useMutation, useQueryClient } from '@tanstack/react-query';
import { HandCoins, Loader2, MessageCircleMore, RotateCcw, ShieldCheck } from 'lucide-react';
import { Link, NavLink, Outlet, useNavigate } from 'react-router-dom';
import { toast } from 'sonner';

import { api, errorMessage } from '../lib/api';
import { clearStoredChatApplicant } from '../lib/storage';
import { cn } from '../lib/utils';
import { Button } from './ui/button';

const NAV_ITEMS = [
  { to: '/umkm', label: 'Tampilan UMKM', shortLabel: 'UMKM', icon: MessageCircleMore },
  { to: '/bpr', label: 'Tampilan BPR', shortLabel: 'BPR', icon: ShieldCheck },
] as const;

/** Shared shell: brand, role switcher (UMKM / BPR) and demo reset. */
export function AppShell() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const reset = useMutation({
    mutationFn: () => api.resetDemo(),
    onSuccess: async () => {
      clearStoredChatApplicant();
      queryClient.clear();
      navigate('/umkm');
      await queryClient.invalidateQueries();
      toast.success('Data demo berhasil direset', {
        description: 'Semua data kembali ke kondisi awal.',
      });
    },
    onError: (error) => {
      toast.error('Gagal mereset data demo', { description: errorMessage(error) });
    },
  });

  return (
    <div className="flex min-h-dvh flex-col">
      <header className="sticky top-0 z-40 border-b border-emerald-900/5 bg-white/90 shadow-[0_1px_0_rgba(15,23,42,0.04)] backdrop-blur supports-[backdrop-filter]:bg-white/80">
        <div className="mx-auto flex h-16 w-full max-w-7xl items-center justify-between gap-2 px-3 sm:gap-4 sm:px-6">
          <Link
            to="/umkm"
            className="group flex min-w-0 shrink-0 items-center gap-2.5 rounded-xl focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2"
            aria-label="SiapKredit — kembali ke tampilan UMKM"
          >
            <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-emerald-600 to-teal-600 text-white shadow-sm transition-transform group-hover:scale-105">
              <HandCoins className="h-5 w-5" />
            </span>
            <span className="min-w-0">
              <span className="block text-[17px] font-extrabold leading-none tracking-tight text-slate-900">
                SiapKredit
              </span>
              <span className="mt-0.5 hidden text-[10px] font-medium leading-tight text-muted-foreground lg:block">
                Pendamping UMKM &amp; Analis Kredit
              </span>
            </span>
          </Link>

          <nav
            aria-label="Pilih tampilan"
            className="flex items-center rounded-full border border-slate-200 bg-slate-100/80 p-1"
          >
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              return (
                <NavLink
                  key={item.to}
                  to={item.to}
                  className={({ isActive }) =>
                    cn(
                      'inline-flex items-center gap-1.5 rounded-full px-2.5 py-1.5 text-xs font-semibold transition-all sm:px-4 sm:text-sm',
                      'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1',
                      isActive
                        ? 'bg-emerald-700 text-white shadow-sm'
                        : 'text-slate-600 hover:text-slate-900',
                    )
                  }
                >
                  <Icon className="h-4 w-4" />
                  <span className="hidden sm:inline">{item.label}</span>
                  <span className="sm:hidden">{item.shortLabel}</span>
                </NavLink>
              );
            })}
          </nav>

          <Button
            variant="outline"
            size="sm"
            onClick={() => reset.mutate()}
            disabled={reset.isPending}
            aria-label="Reset data demo"
            title="Reset data demo"
            className="shrink-0 border-slate-200 px-2.5 sm:px-3"
          >
            {reset.isPending ? (
              <Loader2 className="animate-spin" />
            ) : (
              <RotateCcw />
            )}
            <span className="hidden md:inline">{reset.isPending ? 'Mereset...' : 'Reset demo'}</span>
          </Button>
        </div>
      </header>

      <main className="flex flex-1 flex-col">
        <Outlet />
      </main>
    </div>
  );
}
