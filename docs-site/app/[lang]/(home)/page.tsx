import Link from 'next/link';
import type { Metadata } from 'next';
import {
  BookOpen,
  Cpu,
  Download,
  GraduationCap,
  Lightbulb,
  Lock,
  Palette,
  Sparkles,
  Wrench,
  Zap,
} from 'lucide-react';
import { LandingShowcase } from '@/components/landing-showcase';
import { Kbd } from '@/components/kbd';
import { languageAlternates } from '@/lib/metadata';
import { appVersion, releasesUrl, repoUrl } from '@/lib/shared';

export async function generateMetadata({
  params,
}: {
  params: Promise<{ lang: string }>;
}): Promise<Metadata> {
  const { lang } = await params;
  const isPt = lang === 'pt';
  return {
    title: {
      absolute: isPt
        ? 'SnapKit: Captura de tela para quem escreve documentação'
        : 'SnapKit: Screen capture for people who write documentation',
    },
    description: isPt
      ? 'Capture a tela, anote, copie texto de imagens e grave vídeos ou GIFs no Windows, macOS e Linux. Gratuito, de código aberto e 100% local.'
      : 'Take screenshots, annotate them, copy text from images, and record video or GIFs on Windows, macOS, and Linux. Free, open source, and 100% local.',
    alternates: languageAlternates(lang, '/'),
  };
}

export default async function HomePage({
  params,
}: {
  params: Promise<{ lang: string }>;
}) {
  const { lang } = await params;
  const isPt = lang === 'pt';
  const base = `/${lang}/docs`;

  const showcaseItems = isPt
    ? [
        {
          id: 'editor',
          label: 'Editor completo',
          src: '/media/pt-br-editor.png',
          alt: 'Editor do SnapKit em português com barra de ferramentas, passos numerados, balão e biblioteca',
          caption:
            'Editor completo com 19 ferramentas, passos numerados, balões e biblioteca integrada.',
        },
        {
          id: 'quick',
          label: 'Anotação rápida',
          badge: 'GIF',
          src: '/media/quick-annotation.gif',
          alt: 'Demonstração animada da anotação rápida diretamente sobre a tela',
          caption:
            'Pressione Alt+Shift+S, anote sobre a própria tela e pressione Enter para copiar sem abrir o editor.',
        },
        {
          id: 'themes-gif',
          label: '9 temas ao vivo',
          badge: 'GIF',
          src: '/media/themes-showcase.gif',
          alt: 'Demonstração animada alternando os 9 temas de cores do SnapKit',
          caption:
            'Troque entre 9 temas de cores na hora. No Windows, a barra de título acompanha.',
        },
        {
          id: 'home',
          label: 'Início e biblioteca',
          src: '/media/pt-br-home.png',
          alt: 'Tela inicial do SnapKit em português com cartões de captura e biblioteca lateral',
          caption:
            'Cartões de captura ao lado de um histórico pesquisável, com favoritos, etiquetas e anotações que continuam editáveis.',
        },
      ]
    : [
        {
          id: 'editor',
          label: 'Full editor',
          src: '/media/editor.png',
          alt: 'SnapKit editor with compact tool rail, top capture bar, and library sidebar',
          caption:
            'Full editor with 19 tools, numbered steps, callouts, and an integrated capture library.',
        },
        {
          id: 'quick',
          label: 'Quick annotation',
          badge: 'GIF',
          src: '/media/quick-annotation.gif',
          alt: 'Animated demo of quick annotation directly on the screen',
          caption:
            'Press Alt+Shift+S, annotate in place on your screen, and press Enter to copy without opening the editor.',
        },
        {
          id: 'themes-gif',
          label: '9 live themes',
          badge: 'GIF',
          src: '/media/themes-showcase.gif',
          alt: 'Animated demo switching live across all 9 SnapKit color themes',
          caption:
            'Switch between 9 color themes instantly. On Windows, the title bar follows.',
        },
        {
          id: 'home',
          label: 'Home and library',
          src: '/media/home.png',
          alt: 'SnapKit home screen with capture mode cards and library sidebar',
          caption:
            'Capture cards next to a searchable history, with favorites, tags, and annotations that stay editable.',
        },
      ];

  const gifGallery = isPt
    ? [
        {
          title: 'Ocultar dados sensíveis',
          desc: 'Cubra e-mails, chaves, cartões e CPF com tarjas sólidas e desfoque ou pixelize detalhes de baixo risco.',
          src: '/media/hide-sensitive-data.gif',
          href: `${base}/how-to/hide-sensitive-data`,
        },
        {
          title: 'Setas, formas e balões',
          desc: 'Aponte elementos com setas tracejadas, retângulos arredondados, balões e texto.',
          src: '/media/arrows-shapes-text.gif',
          href: `${base}/how-to/arrows-shapes-text`,
        },
        {
          title: 'Passos numerados e carimbos',
          desc: 'Numere procedimentos automaticamente e adicione carimbos de certo ou de atenção.',
          src: '/media/number-steps.gif',
          href: `${base}/how-to/number-steps`,
        },
        {
          title: 'Marca-texto, holofote e lupa',
          desc: 'Combine o marca-texto translúcido, o holofote e a lupa para destacar detalhes da tela.',
          src: '/media/highlight-magnify.gif',
          href: `${base}/how-to/highlight-and-magnify`,
        },
        {
          title: 'Molduras e fundos em gradiente',
          desc: 'Adicione bordas, sombras e fundos em gradiente para documentação e redes sociais.',
          src: '/media/beautifier-mockups.gif',
          href: `${base}/how-to/crop-resize-frame`,
        },
        {
          title: '9 temas e troca de idioma',
          desc: 'Alterne entre 9 temas de cores e mude a interface entre português e inglês na hora.',
          src: '/media/language-switch.gif',
          href: `${base}/how-to/customize`,
        },
      ]
    : [
        {
          title: 'Hide sensitive data',
          desc: 'Cover emails, keys, and card numbers with solid bars, and blur or pixelate low-risk details.',
          src: '/media/hide-sensitive-data.gif',
          href: `${base}/how-to/hide-sensitive-data`,
        },
        {
          title: 'Arrows, shapes, and callouts',
          desc: 'Point things out with solid or dashed arrows, rounded rectangles, callouts, and labels.',
          src: '/media/arrows-shapes-text.gif',
          href: `${base}/how-to/arrows-shapes-text`,
        },
        {
          title: 'Numbered steps and stamps',
          desc: 'Number procedures automatically, and place check or warning stamps.',
          src: '/media/number-steps.gif',
          href: `${base}/how-to/number-steps`,
        },
        {
          title: 'Highlighter, spotlight, and magnifier',
          desc: 'Combine a translucent highlighter, a spotlight, and a magnifier to point out details.',
          src: '/media/highlight-magnify.gif',
          href: `${base}/how-to/highlight-and-magnify`,
        },
        {
          title: 'Frames and gradient backgrounds',
          desc: 'Add borders, drop shadows, and gradient backgrounds for docs and social media.',
          src: '/media/beautifier-mockups.gif',
          href: `${base}/how-to/crop-resize-frame`,
        },
        {
          title: '9 themes and two languages',
          desc: 'Switch between 9 color themes, and between English and Portuguese, instantly.',
          src: '/media/language-switch.gif',
          href: `${base}/how-to/customize`,
        },
      ];

  const pillars = isPt
    ? [
        {
          icon: Lock,
          title: '100% local e privado',
          body: 'Captura, anotação, OCR e codificação de vídeo rodam no seu computador. Sem conta, sem nuvem e sem telemetria.',
        },
        {
          icon: Sparkles,
          title: 'Gratuito e aberto (MIT)',
          body: 'Sem assinatura, sem plano Pro, sem marca d’água e sem anúncios. Use livremente em casa ou no trabalho.',
        },
        {
          icon: Cpu,
          title: 'Nativo e leve em Rust',
          body: 'Aplicativo nativo único para Windows, macOS e Linux. Cerca de 100 MB de memória em repouso, sem Electron.',
        },
        {
          icon: Zap,
          title: 'Feito para documentação',
          body: 'Anotação rápida, passos numerados, captura com rolagem, OCR que preserva recuos e GIFs para pull requests.',
        },
      ]
    : [
        {
          icon: Lock,
          title: '100% local and private',
          body: 'Capture, annotation, OCR, and video encoding run on your computer. No account, no cloud, and no telemetry.',
        },
        {
          icon: Sparkles,
          title: 'Free and open source (MIT)',
          body: 'No subscription, no Pro tier, no watermark, and no ads. Use it freely at home and at work.',
        },
        {
          icon: Cpu,
          title: 'Lightweight native Rust',
          body: 'One native app for Windows, macOS, and Linux. About 100 MB of memory while idle, without Electron.',
        },
        {
          icon: Zap,
          title: 'Built for documentation',
          body: 'Quick annotation, numbered steps, scrolling capture, OCR that keeps indentation, and GIFs for pull requests.',
        },
      ];

  const diataxis = isPt
    ? [
        {
          icon: GraduationCap,
          title: 'Tutoriais',
          desc: 'Aprenda na prática em 5 a 15 minutos com lições guiadas.',
          href: `${base}/tutorials/first-screenshot`,
        },
        {
          icon: Wrench,
          title: 'Guias práticos',
          desc: 'Procedimentos diretos para concluir uma tarefa específica.',
          href: `${base}/how-to/install`,
        },
        {
          icon: BookOpen,
          title: 'Referência',
          desc: 'Consulte atalhos de teclado, ferramentas, modos e preferências.',
          href: `${base}/reference/keyboard-shortcuts`,
        },
        {
          icon: Lightbulb,
          title: 'Explicação',
          desc: 'Entenda como funcionam o OCR local, a rolagem e as camadas.',
          href: `${base}/explanation/local-first`,
        },
      ]
    : [
        {
          icon: GraduationCap,
          title: 'Tutorials',
          desc: 'Learn by doing in 5 to 15 minutes with guided lessons.',
          href: `${base}/tutorials/first-screenshot`,
        },
        {
          icon: Wrench,
          title: 'How-to guides',
          desc: 'Short, goal-focused procedures to get a specific task done.',
          href: `${base}/how-to/install`,
        },
        {
          icon: BookOpen,
          title: 'Reference',
          desc: 'Look up keyboard shortcuts, editor tools, settings, and limits.',
          href: `${base}/reference/keyboard-shortcuts`,
        },
        {
          icon: Lightbulb,
          title: 'Explanation',
          desc: 'Understand how local OCR, scrolling capture, and layers work.',
          href: `${base}/explanation/local-first`,
        },
      ];

  const faqs = isPt
    ? [
        {
          q: 'O SnapKit é realmente gratuito?',
          a: 'Sim. O SnapKit usa a licença MIT. Não há versão paga, período de teste nem recurso bloqueado.',
        },
        {
          q: 'O SnapKit envia algo pela internet?',
          a: 'Não. Não há telemetria, conta nem envio para a nuvem. A única conexão opcional é verificar atualizações no GitHub.',
        },
        {
          q: 'Onde ficam minhas capturas?',
          a: 'Imagens, vídeos e GIFs ficam na pasta SnapKit, dentro da sua pasta Imagens (Pictures/SnapKit). A biblioteca do SnapKit mostra todos eles.',
        },
        {
          q: 'Funciona em Windows, macOS e Linux?',
          a: `Sim. A versão ${appVersion} tem pacotes para Windows 10 e 11 (64 bits), macOS 12 ou posterior (Apple silicon e Intel) e Linux (x86_64, X11 e Wayland).`,
        },
      ]
    : [
        {
          q: 'Is SnapKit really free?',
          a: 'Yes. SnapKit is released under the MIT License. There is no paid tier, no trial, and no feature held back.',
        },
        {
          q: 'Does SnapKit send anything over the internet?',
          a: 'No. There is no telemetry, no account, and no cloud upload. The only optional connection checks GitHub for updates.',
        },
        {
          q: 'Where are my captures saved?',
          a: 'Images, videos, and GIFs are all in Pictures/SnapKit. The SnapKit library shows them all.',
        },
        {
          q: 'Does it work on Windows, macOS, and Linux?',
          a: `Yes. Version ${appVersion} has packages for Windows 10 and 11 (64-bit), macOS 12 or later (Apple silicon and Intel), and Linux (x86_64, X11 and Wayland).`,
        },
      ];

  return (
    <main className="flex-1">
      {/* Hero */}
      <section className="snapkit-hero-glow border-b border-fd-border px-6 pb-16 pt-14 md:pt-20">
        <div className="mx-auto max-w-5xl text-center">
          <div className="mb-6 inline-flex items-center gap-2 rounded-full border border-fd-border bg-fd-card/80 px-3.5 py-1 text-xs font-medium text-fd-muted-foreground backdrop-blur-sm">
            <span className="h-2 w-2 rounded-full bg-fd-primary" />
            <span>
              v{appVersion} · Windows · macOS · Linux
            </span>
          </div>

          <h1 className="mx-auto max-w-3xl text-4xl font-bold tracking-tight text-fd-foreground sm:text-5xl">
            {isPt
              ? 'A ferramenta de captura de tela para quem escreve documentação'
              : 'The screen capture tool for people who write documentation'}
          </h1>

          <p className="mx-auto mt-5 max-w-2xl text-base text-fd-muted-foreground sm:text-lg">
            {isPt
              ? 'Capture, anote na própria tela, extraia texto com OCR e grave GIFs ou vídeos MP4. Gratuito, de código aberto e 100% local.'
              : 'Capture, annotate right on your screen, extract text with local OCR, and record MP4 videos or GIFs. Free, open source, and 100% local.'}
          </p>

          <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
            <Link
              href={base}
              className="inline-flex items-center gap-2 rounded-lg bg-fd-primary px-5 py-2.5 text-sm font-semibold text-fd-primary-foreground shadow-sm transition hover:opacity-90"
            >
              <BookOpen className="h-4 w-4" />
              <span>{isPt ? 'Ler a documentação' : 'Read the guide'}</span>
            </Link>
            <Link
              href={`${base}/tutorials/first-screenshot`}
              className="inline-flex items-center gap-2 rounded-lg border border-fd-border bg-fd-card px-5 py-2.5 text-sm font-semibold text-fd-foreground transition hover:bg-fd-accent"
            >
              <GraduationCap className="h-4 w-4" />
              <span>{isPt ? 'Começar o tutorial' : 'Start the tutorial'}</span>
            </Link>
            <a
              href={releasesUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-2 rounded-lg border border-fd-border bg-fd-card px-5 py-2.5 text-sm font-semibold text-fd-foreground transition hover:bg-fd-accent"
            >
              <Download className="h-4 w-4" />
              <span>{isPt ? `Baixar v${appVersion}` : `Download v${appVersion}`}</span>
            </a>
          </div>

          <LandingShowcase items={showcaseItems} />
        </div>
      </section>

      {/* See it in action */}
      <section className="border-b border-fd-border px-6 py-16">
        <div className="mx-auto grid max-w-5xl items-center gap-8 md:grid-cols-2">
          <div className="space-y-4">
            <span className="inline-flex items-center gap-1.5 rounded-md bg-fd-primary/10 px-2.5 py-1 text-xs font-semibold text-fd-primary">
              <Zap className="h-3.5 w-3.5" />
              {isPt ? 'Fluxo em 3 segundos' : '3-second workflow'}
            </span>
            <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
              {isPt
                ? 'Anote sem sair da tela'
                : 'Annotate without leaving your screen'}
            </h2>
            <p className="text-fd-muted-foreground">
              {isPt ? (
                <>
                  Pressione <Kbd>Alt</Kbd> + <Kbd>Shift</Kbd> + <Kbd>S</Kbd>,
                  selecione uma área, adicione setas ou texto e pressione{' '}
                  <Kbd>Enter</Kbd>. A imagem vai direto para a área de
                  transferência.
                </>
              ) : (
                <>
                  Press <Kbd>Alt</Kbd> + <Kbd>Shift</Kbd> + <Kbd>S</Kbd>, drag
                  over what you need, add arrows or text, and press{' '}
                  <Kbd>Enter</Kbd>. The annotated image lands straight on your
                  clipboard.
                </>
              )}
            </p>
            <div className="pt-2">
              <Link
                href={`${base}/how-to/quick-annotation`}
                className="text-sm font-semibold text-fd-primary hover:underline"
              >
                {isPt
                  ? 'Ver guia de anotação rápida →'
                  : 'Read the quick annotation guide →'}
              </Link>
            </div>
          </div>

          <div className="overflow-hidden rounded-xl border border-fd-border bg-fd-card shadow-md">
            <img
              src="/media/quick-result.png"
              alt={
                isPt
                  ? 'Resultado da anotação rápida com seta, rótulo e um campo de exemplo desfocado'
                  : 'Quick annotation result with an arrow, a label, and a blurred sample field'
              }
              className="block h-auto w-full"
            />
            <div className="border-t border-fd-border px-4 py-2 text-center text-xs text-fd-muted-foreground">
              {isPt
                ? 'Resultado copiado direto para a área de transferência'
                : 'Result copied directly to the clipboard'}
            </div>
          </div>
        </div>
      </section>

      {/* GIF Gallery: The tools in action */}
      <section className="border-b border-fd-border px-6 py-16">
        <div className="mx-auto max-w-6xl">
          <div className="mb-10 text-center">
            <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
              {isPt
                ? 'Veja as ferramentas em ação'
                : 'See the tools in action'}
            </h2>
            <p className="mt-2 text-fd-muted-foreground">
              {isPt
                ? 'GIFs do SnapKit em uso: anotações, desfoque, lupa, molduras e temas.'
                : 'GIFs of SnapKit in use: annotations, blur, magnifier, frames, and themes.'}
            </p>
          </div>
          <div className="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
            {gifGallery.map((item) => (
              <Link
                key={item.title}
                href={item.href}
                className="group overflow-hidden rounded-xl border border-fd-border bg-fd-card transition hover:border-fd-primary/50 hover:shadow-md"
              >
                <div className="relative bg-fd-muted/30">
                  <span className="pointer-events-none absolute right-2.5 top-2.5 z-10 rounded-full border border-white/15 bg-black/70 px-2 py-0.5 text-[10px] font-semibold text-white backdrop-blur-sm">
                    GIF
                  </span>
                  <img
                    src={item.src}
                    alt={item.title}
                    className="block h-auto w-full object-cover"
                  />
                </div>
                <div className="p-4">
                  <h3 className="font-semibold group-hover:text-fd-primary">
                    {item.title}
                  </h3>
                  <p className="mt-1 text-xs text-fd-muted-foreground">
                    {item.desc}
                  </p>
                </div>
              </Link>
            ))}
          </div>
        </div>
      </section>

      {/* Why SnapKit */}
      <section className="border-b border-fd-border px-6 py-16">
        <div className="mx-auto max-w-5xl">
          <div className="mb-10 text-center">
            <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
              {isPt ? 'Por que usar o SnapKit' : 'Why SnapKit'}
            </h2>
            <p className="mt-2 text-fd-muted-foreground">
              {isPt
                ? 'Projetado para documentação técnica, suporte, QA e desenvolvimento.'
                : 'Designed for technical writing, support teams, QA engineers, and developers.'}
            </p>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            {pillars.map((item) => {
              const Icon = item.icon;
              return (
                <div
                  key={item.title}
                  className="rounded-xl border border-fd-border bg-fd-card p-6 transition hover:border-fd-primary/40"
                >
                  <div className="mb-3 inline-flex h-9 w-9 items-center justify-center rounded-lg bg-fd-primary/10 text-fd-primary">
                    <Icon className="h-5 w-5" />
                  </div>
                  <h3 className="text-base font-semibold">{item.title}</h3>
                  <p className="mt-1.5 text-sm text-fd-muted-foreground">
                    {item.body}
                  </p>
                </div>
              );
            })}
          </div>
        </div>
      </section>

      {/* Explore by Diátaxis */}
      <section className="border-b border-fd-border px-6 py-16">
        <div className="mx-auto max-w-5xl">
          <div className="mb-10 text-center">
            <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
              {isPt ? 'Explore a documentação' : 'Explore the documentation'}
            </h2>
            <p className="mt-2 text-fd-muted-foreground">
              {isPt
                ? 'Organizada pelo framework Diátaxis e escrita seguindo o Microsoft Writing Style Guide.'
                : 'Organized with the Diátaxis framework and written following the Microsoft Writing Style Guide.'}
            </p>
          </div>
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {diataxis.map((card) => {
              const Icon = card.icon;
              return (
                <Link
                  key={card.title}
                  href={card.href}
                  className="group rounded-xl border border-fd-border bg-fd-card p-5 transition hover:border-fd-primary/50 hover:shadow-sm"
                >
                  <Icon className="mb-3 h-5 w-5 text-fd-primary" />
                  <h3 className="font-semibold group-hover:text-fd-primary">
                    {card.title}
                  </h3>
                  <p className="mt-1.5 text-sm text-fd-muted-foreground">
                    {card.desc}
                  </p>
                </Link>
              );
            })}
          </div>
        </div>
      </section>

      {/* Themes and languages */}
      <section className="border-b border-fd-border px-6 py-16">
        <div className="mx-auto grid max-w-5xl items-center gap-8 md:grid-cols-2">
          <div className="overflow-hidden rounded-xl border border-fd-border bg-fd-card shadow-sm">
            <img
              src={isPt ? '/media/pt-br-themes.png' : '/media/themes.png'}
              alt={
                isPt
                  ? 'Preferências do SnapKit em português, com os 9 temas e a escolha de idioma'
                  : 'SnapKit Preferences with 9 color themes and language selector'
              }
              className="block h-auto w-full"
            />
          </div>
          <div className="space-y-4">
            <span className="inline-flex items-center gap-1.5 rounded-md bg-fd-primary/10 px-2.5 py-1 text-xs font-semibold text-fd-primary">
              <Palette className="h-3.5 w-3.5" />
              {isPt ? 'Personalização' : 'Customization'}
            </span>
            <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
              {isPt
                ? '9 temas e interface bilíngue'
                : '9 themes and a bilingual interface'}
            </h2>
            <p className="text-fd-muted-foreground">
              {isPt
                ? 'Escolha entre 9 paletas inspiradas em editores de código, personalize os atalhos globais e alterne o idioma entre português e inglês a qualquer momento.'
                : 'Pick from 9 code-editor-inspired palettes, customize global shortcuts, and switch the interface between English and Portuguese at any time.'}
            </p>
            <Link
              href={`${base}/how-to/customize`}
              className="inline-block text-sm font-semibold text-fd-primary hover:underline"
            >
              {isPt
                ? 'Personalizar temas e atalhos →'
                : 'Customize themes and shortcuts →'}
            </Link>
          </div>
        </div>
      </section>

      {/* FAQ */}
      <section className="px-6 py-16">
        <div className="mx-auto max-w-3xl">
          <h2 className="mb-8 text-center text-2xl font-bold tracking-tight sm:text-3xl">
            {isPt ? 'Perguntas frequentes' : 'Frequently asked questions'}
          </h2>
          <div className="space-y-3">
            {faqs.map((faq) => (
              <details
                key={faq.q}
                className="group rounded-xl border border-fd-border bg-fd-card p-5"
              >
                <summary className="cursor-pointer list-none font-semibold text-fd-foreground">
                  {faq.q}
                </summary>
                <p className="mt-2 text-sm text-fd-muted-foreground">{faq.a}</p>
              </details>
            ))}
          </div>
        </div>
      </section>

      {/* Footer */}
      <footer className="border-t border-fd-border px-6 py-8 text-center text-xs text-fd-muted-foreground">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-4">
          <span>
            SnapKit v{appVersion} · {isPt ? 'Licença MIT' : 'MIT License'}
          </span>
          <div className="flex items-center gap-4">
            <a
              href={repoUrl}
              target="_blank"
              rel="noreferrer"
              className="hover:text-fd-foreground"
            >
              GitHub
            </a>
            <Link
              href={isPt ? '/en/' : '/pt/'}
              className="hover:text-fd-foreground"
            >
              {isPt ? 'English' : 'Português (BR)'}
            </Link>
          </div>
        </div>
      </footer>
    </main>
  );
}
