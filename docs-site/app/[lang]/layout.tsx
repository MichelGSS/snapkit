import type { ReactNode } from 'react';
import { Provider } from '@/components/provider';
import { bodyClassName, fontVariables } from '@/lib/fonts';
import { htmlLang, i18n } from '@/lib/i18n';
import { siteMetadata } from '@/lib/metadata';
import '../global.css';

export const metadata = siteMetadata;

/** Root layout of each language: it writes the right `lang` in the exported HTML. */
export default async function LangLayout({
  params,
  children,
}: {
  params: Promise<{ lang: string }>;
  children: ReactNode;
}) {
  const { lang } = await params;

  return (
    <html lang={htmlLang(lang)} className={fontVariables} suppressHydrationWarning>
      <body className={bodyClassName}>
        <Provider lang={lang}>{children}</Provider>
      </body>
    </html>
  );
}

export function generateStaticParams() {
  return i18n.languages.map((lang) => ({ lang }));
}
