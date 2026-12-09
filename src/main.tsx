import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { WidgetApp } from './windows/widget/WidgetApp';
import './styles/global.css';

const root = document.getElementById('root');
if (!root) {
  throw new Error('No se encontró el elemento #root en index.html');
}

createRoot(root).render(
  <StrictMode>
    <WidgetApp />
  </StrictMode>,
);
