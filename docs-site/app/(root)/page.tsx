'use client';

import { useEffect } from 'react';
import Link from 'next/link';

export default function RootRedirectPage() {
  useEffect(() => {
    const lang = navigator.language?.toLowerCase() ?? 'en';
    const target = lang.startsWith('pt') ? '/pt/' : '/en/';
    window.location.replace(target);
  }, []);

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-6 px-6 text-center">
      <noscript>
        <meta httpEquiv="refresh" content="0;url=/en/" />
      </noscript>
      <img src="/logo.svg" alt="SnapKit" width={56} height={56} className="rounded-xl" />
      <div className="space-y-2">
        <h1 className="text-2xl font-bold tracking-tight">SnapKit documentation</h1>
        <p className="text-sm text-fd-muted-foreground">
          Choose your language / <span lang="pt-BR">Escolha seu idioma</span>
        </p>
      </div>
      <div className="flex flex-wrap items-center justify-center gap-3">
        <Link
          href="/en/"
          className="rounded-lg bg-fd-primary px-4 py-2 text-sm font-medium text-fd-primary-foreground transition hover:opacity-90"
        >
          English
        </Link>
        <Link
          href="/pt/"
          className="rounded-lg border border-fd-border bg-fd-card px-4 py-2 text-sm font-medium transition hover:bg-fd-accent"
        >
          Português (BR)
        </Link>
      </div>
    </main>
  );
}
