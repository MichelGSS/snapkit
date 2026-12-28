import type { MetadataRoute } from 'next';
import { i18n } from '@/lib/i18n';
import { siteUrl } from '@/lib/shared';
import { source } from '@/lib/source';

export const dynamic = 'force-static';

/** Every page in both languages, each entry with links to its versions in the other one. */
export default function sitemap(): MetadataRoute.Sitemap {
  const docs = source
    .getPages(i18n.defaultLanguage)
    .map((page) => `/${['docs', ...page.slugs].join('/')}/`);

  return ['/', ...docs].flatMap((path) => {
    const languages = {
      en: `${siteUrl}/en${path}`,
      'pt-BR': `${siteUrl}/pt${path}`,
      'x-default': `${siteUrl}/en${path}`,
    };

    return i18n.languages.map((lang) => ({
      url: `${siteUrl}/${lang}${path}`,
      alternates: { languages },
    }));
  });
}
