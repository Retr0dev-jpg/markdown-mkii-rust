import { describe, expect, it } from 'vitest';

import { dayTitle, groupOf, isoDay, shortDate } from './dates';

const now = new Date(2026, 11, 17, 0, 30).getTime();

describe('dates', () => {
  it('groups by calendar day, not by hours', () => {
    expect(groupOf(new Date(2026, 11, 17, 0, 5).getTime(), now)).toBe('today');
    expect(groupOf(new Date(2026, 11, 16, 23, 59).getTime(), now)).toBe('yesterday');
    expect(groupOf(new Date(2026, 11, 1).getTime(), now)).toBe('thisMonth');
    expect(groupOf(new Date(2025, 11, 17).getTime(), now)).toBe('older');
    expect(groupOf(new Date(2026, 11, 18).getTime(), now)).toBe('today');
  });

  it('writes short dates', () => {
    expect(shortDate(new Date(2026, 11, 17, 0, 5).getTime(), 'it', 'Ieri', now)).toBe('00:05');
    expect(shortDate(new Date(2026, 11, 16).getTime(), 'it', 'Ieri', now)).toBe('Ieri');
    expect(shortDate(new Date(2026, 9, 4).getTime(), 'it', 'Ieri', now)).toBe('4 ott');
    expect(shortDate(new Date(2024, 2, 12).getTime(), 'it', 'Ieri', now)).toBe('12/03/24');
  });

  it('names days and files', () => {
    expect(dayTitle(now, 'it')).toBe('Giovedì 17 dicembre 2026');
    expect(isoDay(now)).toBe('2026-12-17');
  });
});
