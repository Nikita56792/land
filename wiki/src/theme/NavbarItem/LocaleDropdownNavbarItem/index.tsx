import React from 'react';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import {useAlternatePageUtils} from '@docusaurus/theme-common/internal';
import {languageKey} from '../../../docsLanguage';

export default function LocaleDropdownNavbarItem({mobile}: {mobile?: boolean}) {
  const {i18n: {currentLocale, locales}} = useDocusaurusContext();
  const {createUrl} = useAlternatePageUtils();
  const Container = mobile ? 'li' : 'div';
  return (
    <Container className={mobile ? 'menu__list-item' : 'navbar__item'}>
      <select
        className="docs-language"
        aria-label={currentLocale === 'ru' ? 'Язык документации' : 'Documentation language'}
        value={currentLocale}
        onChange={event => {
          const locale = event.target.value;
          const url = new URL(window.location.href);
          url.pathname = createUrl({locale, fullyQualified: false});
          url.searchParams.delete('docsLang');
          try {
            localStorage.setItem(languageKey, locale);
          } catch {
            // Keep an explicit choice on this URL if storage is unavailable.
            url.searchParams.set('docsLang', locale);
          }
          window.location.assign(url.href);
        }}>
        {locales.map(locale => <option key={locale} value={locale} lang={locale}>{locale.toUpperCase()}</option>)}
      </select>
    </Container>
  );
}
