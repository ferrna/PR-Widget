import type { ReactNode } from 'react';

/**
 * Íconos SVG en línea (sin dependencias ni recursos remotos). Son decorativos: el botón
 * que los contiene lleva su nombre accesible.
 */
type IconProps = { size?: number };

function Svg({ size = 16, children }: IconProps & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" />
      <path d="M13.5 2.5v3h-3" />
    </Svg>
  );
}

export function SettingsIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
    </Svg>
  );
}

/** Compactar: dos flechas que se juntan. */
export function CompactIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 2.5 8 6l4-3.5M4 13.5 8 10l4 3.5" />
    </Svg>
  );
}

/** Expandir: dos flechas que se separan. */
export function ExpandIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 6 8 2.5 12 6M4 10l4 3.5 4-3.5" />
    </Svg>
  );
}

/** Flecha hacia abajo; rotada 180° con `open`. */
export function ChevronIcon({ open = false, ...props }: IconProps & { open?: boolean }) {
  return (
    <Svg {...props}>
      <path d={open ? 'M4 10l4-4 4 4' : 'M4 6l4 4 4-4'} />
    </Svg>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 4l8 8M12 4l-8 8" />
    </Svg>
  );
}

/** Capa de fondo: la ventana (rellena) detrás de otra. */
export function LayerBottomIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="6" y="6" width="8" height="7" rx="1" fill="currentColor" stroke="none" />
      <rect x="2" y="3" width="8" height="7" rx="1" fill="var(--bg-panel)" />
    </Svg>
  );
}

/** Siempre encima: la ventana (rellena) delante de otra. */
export function LayerTopIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="6" y="6" width="8" height="7" rx="1" />
      <rect x="2" y="3" width="8" height="7" rx="1" fill="currentColor" stroke="none" />
    </Svg>
  );
}
