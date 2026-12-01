import React from 'react';
import useBaseUrl from '@docusaurus/useBaseUrl';
import {useThemeConfig} from '@docusaurus/theme-common';

export default function NavbarLogo() {
  const {navbar: {title, logo}} = useThemeConfig();
  const image = useBaseUrl(logo?.src ?? '');
  return (
    <a className="navbar__brand" href={logo?.href}>
      <span className="navbar__logo"><img src={image} alt={logo?.alt ?? ''} /></span>
      <b className="navbar__title text--truncate">{title}</b>
    </a>
  );
}
