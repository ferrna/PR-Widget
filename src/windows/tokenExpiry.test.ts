import { describe, expect, it } from 'vitest';
import { expiryNotice, formatDate } from './tokenExpiry';

describe('expiryNotice', () => {
  it('sin fecha no avisa', () => {
    expect(expiryNotice(null, null)).toBeNull();
  });

  it('lejos del vencimiento solo informa la fecha', () => {
    expect(expiryNotice(203, '2027-06-30')).toEqual({
      tone: 'ok',
      text: 'Vence el 30/06/2027 (en 203 días).',
    });
  });

  it('avisa desde 14 días antes', () => {
    expect(expiryNotice(15, null)?.tone).toBe('ok');
    expect(expiryNotice(14, '2027-06-30')).toEqual({
      tone: 'warning',
      text: 'El token vence en 14 días (30/06/2027).',
    });
    expect(expiryNotice(1, null)).toEqual({ tone: 'warning', text: 'El token vence mañana.' });
  });

  it('hoy o vencido es un error', () => {
    expect(expiryNotice(0, '2027-06-30')).toEqual({
      tone: 'danger',
      text: 'El token vence hoy.',
    });
    expect(expiryNotice(-3, '2027-06-30')).toEqual({
      tone: 'danger',
      text: 'El token venció el 30/06/2027.',
    });
  });

  it('formatea fechas ISO y deja otras como están', () => {
    expect(formatDate('2027-06-30')).toBe('30/06/2027');
    expect(formatDate('mañana')).toBe('mañana');
  });
});
