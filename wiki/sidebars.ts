import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  docsSidebar: [
    {
      type: 'doc',
      id: 'intro',
      label: 'Введение и карта знаний',
    },
    {
      type: 'category',
      label: 'Архитектура Wii U',
      collapsed: false,
      items: [
        'wiiu/hardware-architecture',
        'wiiu/porting-methodologies',
      ],
    },
    {
      type: 'category',
      label: 'Порты игр для Wii U',
      collapsed: false,
      items: [
        'games/minecraft',
        'games/buckshot-roulette',
        'games/slime-rancher',
        'games/animal-crossing',
        'games/subnautica',
      ],
    },
    {
      type: 'category',
      label: 'Приложения для macOS',
      collapsed: false,
      items: [
        'mac/epidaurus',
        'mac/kraken',
      ],
    },
    {
      type: 'category',
      label: 'AsiWin (Windows 11 ARM64)',
      collapsed: false,
      items: [
        'macwin/architecture',
      ],
    },
    {
      type: 'category',
      label: 'Инфраструктура и лаунчер',
      collapsed: false,
      items: [
        'infrastructure/parhelio-launcher',
        'infrastructure/mirrors-and-deploy',
      ],
    },
    {
      type: 'category',
      label: 'История и методология',
      collapsed: false,
      items: [
        'history/creation-and-ai',
      ],
    },
  ],
};

export default sidebars;
