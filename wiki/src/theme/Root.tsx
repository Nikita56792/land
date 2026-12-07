import React, {useEffect, type ReactNode} from 'react';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import {preferredDocsLanguage} from '../docsLanguage';

export default function Root({children}: {children: ReactNode}) {
  const {i18n: {currentLocale, locales, localeConfigs}} = useDocusaurusContext();

  useEffect(() => {
    // /docs/ is the existing entry point from the landing page and old bookmarks.
    // An explicit /docs/en/ URL already identifies the requested edition.
    if (currentLocale !== 'ru' || !locales.includes('en')) return;
    const url = new URL(window.location.href);
    if (url.searchParams.get('docsLang') === 'ru' || preferredDocsLanguage() === 'ru') return;
    const ruBase = localeConfigs.ru.baseUrl;
    const enBase = localeConfigs.en.baseUrl;
    if (ruBase === enBase || !url.pathname.startsWith(ruBase)) return;
    url.pathname = enBase + url.pathname.slice(ruBase.length);
    window.location.replace(url.href);
  }, [currentLocale, locales, localeConfigs]);

  return <>{children}</>;
}
