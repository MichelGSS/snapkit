import type { BaseLayoutProps } from 'fumadocs-ui/layouts/shared';
import { appName, repoUrl, releasesUrl } from './shared';
import { i18n } from './i18n';

export function baseOptions(locale: string): BaseLayoutProps {
  const isPt = locale === 'pt';

  return {
    i18n,
    nav: {
      url: `/${locale}`,
      title: (
        <span className="inline-flex items-center gap-2.5 font-semibold tracking-tight">
          <img
            src="/logo.svg"
            alt=""
            width={24}
            height={24}
            className="rounded-md"
          />
          <span>{appName}</span>
        </span>
      ),
    },
    links: [
      {
        text: isPt ? 'Documentação' : 'Docs',
        url: `/${locale}/docs`,
        active: 'nested-url',
      },
      {
        text: isPt ? 'Tutoriais' : 'Tutorials',
        url: `/${locale}/docs/tutorials/first-screenshot`,
      },
      {
        text: isPt ? 'Referência' : 'Reference',
        url: `/${locale}/docs/reference/keyboard-shortcuts`,
      },
      {
        text: isPt ? 'Baixar' : 'Download',
        url: releasesUrl,
        external: true,
      },
    ],
    githubUrl: repoUrl,
  };
}
