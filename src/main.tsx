import { getCurrentWindow } from '@tauri-apps/api/window';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { AppForWindow } from './windows/AppForWindow';
import './styles/global.css';

const root = document.getElementById('root');
if (!root) {
  throw new Error('No se encontró el elemento #root en index.html');
}

createRoot(root).render(
  <StrictMode>
    <AppForWindow label={getCurrentWindow().label} />
  </StrictMode>,
);
