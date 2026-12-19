import { CheckCircle2, Clock3, FilePenLine, XCircle, type LucideIcon } from 'lucide-react';

import { Badge, type BadgeProps } from './ui/badge';
import { cn } from '../lib/utils';

interface StatusMeta {
  label: string;
  variant: BadgeProps['variant'];
  icon: LucideIcon;
}

const STATUS_META: Record<string, StatusMeta> = {
  draft: { label: 'Draft', variant: 'muted', icon: FilePenLine },
  submitted: { label: 'Diajukan', variant: 'info', icon: Clock3 },
  approved: { label: 'Disetujui', variant: 'success', icon: CheckCircle2 },
  rejected: { label: 'Ditolak', variant: 'destructive', icon: XCircle },
};

export function StatusBadge({ status, className }: { status: string | null | undefined; className?: string }) {
  const key = (status ?? 'draft').toLowerCase();
  const meta = STATUS_META[key] ?? {
    label: status ?? 'Tidak diketahui',
    variant: 'outline' as const,
    icon: FilePenLine,
  };
  const Icon = meta.icon;
  return (
    <Badge variant={meta.variant} className={cn('px-2.5', className)}>
      <Icon />
      {meta.label}
    </Badge>
  );
}
