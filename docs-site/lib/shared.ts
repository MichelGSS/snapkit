import { createGetUrl } from 'fumadocs-core/source';

export const appName = 'SnapKit';
export const appVersion = '0.9.0';
export const siteUrl = 'https://docs.snapkitapp.xyz';
export const docsRoute = '/docs';
export const docsImageRoute = '/og/docs';

export const gitConfig = {
  user: 'MichelGSS',
  repo: 'snapkit',
  branch: 'main',
};

export const releasesUrl = `https://github.com/${gitConfig.user}/${gitConfig.repo}/releases/latest`;
export const repoUrl = `https://github.com/${gitConfig.user}/${gitConfig.repo}`;

const getImageUrl = createGetUrl(docsImageRoute);

export function getPageImageUrl(page: { slugs: string[]; locale?: string }) {
  const segments = [...page.slugs, 'image.png'];

  return { segments, url: getImageUrl(segments, page.locale) };
}
