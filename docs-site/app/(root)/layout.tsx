import type { ReactNode } from 'react';
import { bodyClassName, fontVariables } from '@/lib/fonts';
import { siteMetadata } from '@/lib/metadata';
import '../global.css';

export const metadata = siteMetadata;

/** Root layout of `/`, the language chooser. The pages in each language use `app/[lang]/layout.tsx`. */
export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" className={fontVariables} suppressHydrationWarning>
      <body className={bodyClassName}>{children}</body>
    </html>
  );
}
