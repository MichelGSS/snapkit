# docs-site

This is a Next.js application generated with
[Create Fumadocs](https://github.com/fuma-nama/fumadocs).

It is a Next.js app with [Static Export](https://nextjs.org/docs/app/guides/static-exports) configured.

Run development server:

```bash
npm run dev
# or
pnpm dev
# or
yarn dev
```

Open http://localhost:3000 with your browser to see the result.

## Explore

In the project, you can see:

- `lib/source.ts`: Code for content source adapter, [`loader()`](https://fumadocs.dev/docs/headless/source-api) provides the interface to access your content.
- `lib/layout.shared.tsx`: Shared options for layouts, optional but preferred to keep.

| Route                     | Description                                                       |
| ------------------------- | ----------------------------------------------------------------- |
| `app/(root)`              | The root page (`/`), which sends readers to their language.       |
| `app/[lang]`              | The root layout for each language, with the `lang` attribute.     |
| `app/[lang]/(home)`       | The landing page.                                                 |
| `app/[lang]/docs`         | The documentation layout and pages.                               |
| `app/api/search/route.ts` | The Route Handler for search.                                     |
| `app/sitemap.ts`          | The sitemap, with both languages and their alternates.            |
| `app/global-not-found.tsx`| The 404 page, needed because there is more than one root layout.  |

On Windows, run `npm run build` from PowerShell or Command Prompt. From Git Bash,
the build can fail with "Export source doesn't exist in target module".

### Fumadocs MDX

Collections are defined with the [Macro API](https://fumadocs.dev/docs/mdx/macro) in `lib/source.ts`.

Read the [Introduction](https://fumadocs.dev/docs/mdx) for further details.

## Learn more

To learn more about Next.js and Fumadocs, take a look at the following
resources:

- [Next.js documentation](https://nextjs.org/docs): Next.js features and API.
- [Learn Next.js](https://nextjs.org/learn): an interactive Next.js tutorial.
- [Fumadocs](https://fumadocs.dev): the documentation framework.
