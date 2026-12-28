import type { ReactNode } from 'react';

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex min-w-[1.5rem] items-center justify-center rounded-md border border-fd-border bg-fd-muted px-1.5 py-0.5 font-mono text-[0.78em] font-semibold text-fd-foreground shadow-[0_1px_0_0_var(--color-fd-border)]">
      {children}
    </kbd>
  );
}
