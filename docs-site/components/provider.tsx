'use client';
import SearchDialog from '@/components/search';
import { RootProvider } from 'fumadocs-ui/provider/next';
import { i18nUI } from '@/lib/i18n';
import type { ReactNode } from 'react';

export function Provider({
  lang,
  children,
}: {
  lang: string;
  children: ReactNode;
}) {
  return (
    <RootProvider
      i18n={i18nUI.provider(lang)}
      search={{ SearchDialog }}
    >
      {children}
    </RootProvider>
  );
}
