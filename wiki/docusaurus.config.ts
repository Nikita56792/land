import {existsSync, readdirSync} from 'node:fs';
import {join} from 'node:path';
import {themes as prismThemes} from 'prism-react-renderer';
import type {Config} from '@docusaurus/types';
import type * as Preset from '@docusaurus/preset-classic';

const englishDocs = join(__dirname, 'i18n/en/docusaurus-plugin-content-docs/current');
function hasEnglishDocs(source: string, translated: string): boolean {
  return readdirSync(source, {withFileTypes: true}).every(entry => {
    const target = join(translated, entry.name);
    if (entry.isDirectory()) return hasEnglishDocs(join(source, entry.name), target);
    return !/\.mdx?$/.test(entry.name) || existsSync(target);
  });
}
const englishAvailable = existsSync(englishDocs) && hasEnglishDocs(join(__dirname, 'docs'), englishDocs);
const english = process.env.DOCUSAURUS_CURRENT_LOCALE === 'en';

const config: Config = {
  title: english ? 'Parhelio — Technical documentation' : 'Parhelio — Техническая документация',
  tagline: english ? 'Engineering documentation for Nintendo Wii U ports and native Apple Silicon software' : 'Инженерная база знаний по портам Nintendo Wii U (Cafe OS / GX2) и нативному ПО для Apple Silicon',
  favicon: 'img/favicon.svg',

  url: 'https://parhelio.ru',
  baseUrl: '/docs/',
  trailingSlash: true,

  onBrokenLinks: 'warn',

  i18n: {
    defaultLocale: 'ru',
    locales: englishAvailable ? ['ru', 'en'] : ['ru'],
  },

  markdown: {
    mermaid: true,
    hooks: {
      onBrokenMarkdownLinks: 'warn',
    },
  },

  themes: [
    '@docusaurus/theme-mermaid',
    [
      '@easyops-cn/docusaurus-search-local',
      {
        hashed: true,
        language: ['ru', 'en'],
        docsRouteBasePath: '/',
        indexBlog: false,
        highlightSearchTermsOnTargetPage: true,
        explicitSearchResultPath: true,
        searchBarShortcutHint: false,
      },
    ],
  ],

  presets: [
    [
      'classic',
      {
        docs: {
          routeBasePath: '/',
          sidebarPath: './sidebars.ts',
          showLastUpdateTime: false,
          showLastUpdateAuthor: false,
        },
        blog: false,
        theme: {
          customCss: './src/css/custom.css',
        },
      } satisfies Preset.Options,
    ],
  ],

  themeConfig: {
    colorMode: {
      defaultMode: 'light',
      disableSwitch: false,
      respectPrefersColorScheme: true,
    },
    docs: {
      sidebar: {
        hideable: true,
        autoCollapseCategories: false,
      },
    },
    tableOfContents: {
      minHeadingLevel: 2,
      maxHeadingLevel: 4,
    },
    navbar: {
      title: 'PARHELIO',
      logo: {
        alt: '',
        src: 'img/mark.svg?v=03',
        href: '/#home',
      },
      items: [
        {
          type: 'html',
          position: 'left',
          value: `<a class="navbar__link" href="/#home">${english ? 'Home' : 'Главная'}</a>`,
        },
        {
          type: 'html',
          position: 'left',
          value: `<a class="navbar__link" href="/#games">${english ? 'Wii U games' : 'Игры Wii U'}</a>`,
        },
        {
          type: 'html',
          position: 'left',
          value: `<a class="navbar__link" href="/#apps">${english ? 'Mac apps' : 'Приложения Mac'}</a>`,
        },
        {
          type: 'html',
          position: 'left',
          value: '<a class="navbar__link" href="/#asiwin">AsiWin</a>',
        },
        {
          type: 'docSidebar',
          sidebarId: 'docsSidebar',
          position: 'left',
          label: 'Документация',
        },
        {
          type: 'html',
          position: 'left',
          value: `<a class="navbar__link" href="/#updates">${english ? 'Updates' : 'Обновления'}</a>`,
        },
        ...(englishAvailable ? [{type: 'localeDropdown' as const, position: 'right' as const}] : []),
        {
          href: 'https://github.com/Nikita56792',
          label: 'GitHub',
          position: 'right',
        },
      ],
    },
    footer: {
      style: 'dark',
      links: [
        {
          title: 'Платформа Wii U',
          items: [
            {label: 'Архитектура Wii U', to: '/wiiu/hardware-architecture/'},
            {label: 'Методы портирования', to: '/wiiu/porting-methodologies/'},
            {label: 'Minecraft: Wii U Edition', to: '/games/minecraft/'},
            {label: 'Buckshot Roulette', to: '/games/buckshot-roulette/'},
            {label: 'Slime Rancher', to: '/games/slime-rancher/'},
            {label: 'Animal Crossing: NH', to: '/games/animal-crossing/'},
            {label: 'Subnautica', to: '/games/subnautica/'},
          ],
        },
        {
          title: 'Приложения macOS и AsiWin',
          items: [
            {label: 'Epidaurus', to: '/mac/epidaurus/'},
            {label: 'Kraken', to: '/mac/kraken/'},
            {label: 'AsiWin (Windows 11 ARM64)', to: '/macwin/architecture/'},
          ],
        },
        {
          title: 'Инфраструктура и сайт',
          items: [
            {label: 'Parhelio Launcher', to: '/infrastructure/parhelio-launcher/'},
            {label: 'Зеркала и деплой', to: '/infrastructure/mirrors-and-deploy/'},
            {label: 'История и ИИ-модели', to: '/history/creation-and-ai/'},
            {label: 'Главная parhelio.ru', href: 'https://parhelio.ru/#home'},
            {label: 'GitHub @Nikita56792', href: 'https://github.com/Nikita56792'},
          ],
        },
      ],
    },
    prism: {
      theme: prismThemes.github,
      darkTheme: prismThemes.oneDark,
      additionalLanguages: ['bash', 'c', 'cpp', 'rust', 'swift', 'json', 'glsl', 'cmake', 'ini'],
    },
    mermaid: {
      theme: {light: 'neutral', dark: 'dark'},
    },
  } satisfies Preset.ThemeConfig,
};

export default config;
