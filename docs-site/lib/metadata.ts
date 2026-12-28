import type { Metadata } from 'next';
import { siteUrl } from './shared';

/** Metadata shared by every root layout. Pages override the title and description. */
export const siteMetadata: Metadata = {
  metadataBase: new URL(siteUrl),
  title: {
    template: '%s | SnapKit',
    default: 'SnapKit: Screen capture for people who write documentation',
  },
  description:
    'Free, open-source, 100% local screen capture, annotation, OCR, and video recording for Windows, macOS, and Linux.',
  icons: {
    icon: '/logo.svg',
    shortcut: '/snapkit.ico',
  },
};

/** Canonical URL and language alternates of a page. `path` comes after the language, like `/docs/`. */
export function languageAlternates(lang: string, path: string): Metadata['alternates'] {
  return {
    canonical: `/${lang}${path}`,
    languages: {
      en: `/en${path}`,
      'pt-BR': `/pt${path}`,
      'x-default': `/en${path}`,
    },
  };
}
