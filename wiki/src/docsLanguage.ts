// The landing page writes this key only when the visitor chooses a language.
export const languageKey = 'parhelio-lang';

export function preferredDocsLanguage(): 'ru' | 'en' {
  let language = navigator.languages?.[0] || navigator.language;
  try {
    language = localStorage.getItem(languageKey) || language;
  } catch {
    // The browser language is still available when storage is disabled.
  }
  return /^ru(?:-|$)/i.test(language) ? 'ru' : 'en';
}
