import { CheckCircle2, XCircle } from 'lucide-react';

import type { DocumentStatus } from '../lib/types';
import { cn } from '../lib/utils';

interface DocumentsChecklistProps {
  documents: DocumentStatus[];
  compact?: boolean;
  className?: string;
}

/** Four required documents (KTP, NIB, NPWP, rekening usaha) with availability state. */
export function DocumentsChecklist({ documents, compact = false, className }: DocumentsChecklistProps) {
  if (documents.length === 0) {
    return <p className="text-xs text-muted-foreground">Belum ada data dokumen.</p>;
  }

  return (
    <ul className={cn('grid grid-cols-2 gap-2', className)}>
      {documents.map((doc) => (
        <li
          key={doc.type}
          className={cn(
            'flex min-w-0 items-center gap-2 rounded-xl border',
            doc.provided
              ? 'border-emerald-100 bg-emerald-50/70 text-emerald-900'
              : 'border-rose-100 bg-rose-50/60 text-slate-600',
            compact ? 'px-2 py-1.5 text-[11px]' : 'px-3 py-2.5 text-xs sm:text-sm',
          )}
        >
          {doc.provided ? (
            <CheckCircle2 className={cn('shrink-0 text-emerald-600', compact ? 'h-3.5 w-3.5' : 'h-4 w-4')} />
          ) : (
            <XCircle className={cn('shrink-0 text-rose-500', compact ? 'h-3.5 w-3.5' : 'h-4 w-4')} />
          )}
          <span className="truncate font-medium">{doc.label}</span>
          <span className="sr-only">{doc.provided ? '(tersedia)' : '(belum ada)'}</span>
        </li>
      ))}
    </ul>
  );
}
