import { defineI18n } from 'fumadocs-core/i18n';
import { defineI18nUI } from 'fumadocs-ui/i18n';

export const i18n = defineI18n({
  defaultLanguage: 'en',
  languages: ['en', 'pt'],
});

/** The `lang` attribute (BCP 47) for a site language. */
export function htmlLang(lang: string) {
  return lang === 'pt' ? 'pt-BR' : lang;
}

export const i18nUI = defineI18nUI(i18n, {
  en: {
    displayName: 'English',
  },
  pt: {
    displayName: 'Português (BR)',
    'Search(search dialog)': 'Pesquisar',
    'Search(search trigger)': 'Pesquisar',
    'No results found(search dialog)': 'Nenhum resultado encontrado',
    'Search failed(search dialog)': 'Falha na pesquisa',
    'Search failed, showing results for {query}(search dialog)':
      'Falha na pesquisa, exibindo resultados para {query}',
    'On this page(table of contents)': 'Nesta página',
    'No Headings(table of contents)': 'Sem seções',
    'Table of Contents(inline table of contents)': 'Índice',
    'Next Page(pagination)': 'Próxima página',
    'Previous Page(pagination)': 'Página anterior',
    'Choose a language(language switcher)': 'Escolher idioma',
    'Language(language switcher)': 'Idioma',
    'Last updated on(page footer)': 'Última atualização em',
    'Edit on GitHub(edit page)': 'Editar no GitHub',
    'Copy Markdown(page actions)': 'Copiar Markdown',
    'Copied Markdown(page actions)': 'Markdown copiado',
    'View as Markdown(page actions)': 'Ver como Markdown',
    'Open(page actions)': 'Abrir',
    'Open in GitHub(page actions)': 'Abrir no GitHub',
    'Hide Sidebar(sidebar)': 'Ocultar barra lateral',
    'Show Sidebar(sidebar)': 'Mostrar barra lateral',
    'Close Sidebar(sidebar)(aria-label)': 'Fechar barra lateral',
    'Open Sidebar(sidebar)(aria-label)': 'Abrir barra lateral',
    'Collapse Sidebar(sidebar)(aria-label)': 'Recolher barra lateral',
    'Open Search(search trigger)(aria-label)': 'Abrir pesquisa',
    'Close Search(search dialog)(aria-label)': 'Fechar pesquisa',
    'Light(theme switcher)(aria-label)': 'Claro',
    'Dark(theme switcher)(aria-label)': 'Escuro',
    'System(theme switcher)(aria-label)': 'Sistema',
    'Toggle Theme(theme switcher)(aria-label)': 'Alternar tema',
    'Theme(site menu)': 'Tema',
    'Back to Home(404 not found page)': 'Voltar ao início',
    'Page Not Found(404 not found page)': 'Página não encontrada',
    'The page you are looking for might have been removed, had its name changed, or is temporarily unavailable.(404 not found page)':
      'A página que você procura pode ter sido removida, renomeada ou está temporariamente indisponível.',
    'Skip to Content(skip link)': 'Ir para o conteúdo',
  },
});
