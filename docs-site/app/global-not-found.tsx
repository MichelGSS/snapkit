import type { Metadata } from 'next';
import { bodyClassName, fontVariables } from '@/lib/fonts';
import './global.css';

export const metadata: Metadata = {
  title: 'Page not found | SnapKit',
  description: 'This page of the SnapKit documentation does not exist or has moved.',
};

/** The exported `404.html`. It has no language of its own, so it offers both. */
export default function GlobalNotFound() {
  return (
    <html lang="en" className={fontVariables}>
      <body className={bodyClassName}>
        <main className="flex min-h-screen flex-col items-center justify-center gap-6 px-6 text-center">
          <img src="/logo.svg" alt="SnapKit" width={56} height={56} className="rounded-xl" />
          <div className="space-y-2">
            <h1 className="text-2xl font-bold tracking-tight">Page not found</h1>
            <p className="text-sm text-fd-muted-foreground">
              This page does not exist or has moved.
            </p>
            <p lang="pt-BR" className="text-sm text-fd-muted-foreground">
              Esta página não existe ou mudou de endereço.
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-3">
            <a
              href="/en/docs/"
              className="rounded-lg bg-fd-primary px-4 py-2 text-sm font-medium text-fd-primary-foreground transition hover:opacity-90"
            >
              Documentation in English
            </a>
            <a
              href="/pt/docs/"
              lang="pt-BR"
              className="rounded-lg border border-fd-border bg-fd-card px-4 py-2 text-sm font-medium transition hover:bg-fd-accent"
            >
              Documentação em português
            </a>
          </div>
        </main>
      </body>
    </html>
  );
}
