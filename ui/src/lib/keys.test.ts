import { describe, expect, it } from 'vitest';

import { acceptable, combination, shown } from './keys';

const press = (key: string, code: string, held: Partial<KeyboardEvent> = {}) =>
  combination({ key, code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...held } as KeyboardEvent);

describe('shortcuts', () => {
  it('are named by key, not by the sign it writes', () => {
    expect(press('e', 'KeyE', { ctrlKey: true, shiftKey: true })).toBe('Ctrl+Shift+E');
    expect(press('!', 'Digit1', { ctrlKey: true, shiftKey: true })).toBe('Ctrl+Shift+1');
    expect(press('F6', 'F6')).toBe('F6');
    expect(press('Control', 'ControlLeft', { ctrlKey: true })).toBe('');
  });

  it('cannot take the keys used to write', () => {
    expect(acceptable('Ctrl+K')).toBe(true);
    expect(acceptable('F9')).toBe(true);
    expect(acceptable('K')).toBe(false);
    expect(acceptable('Shift+K')).toBe(false);
    expect(acceptable('Ctrl+C')).toBe(false);
    expect(acceptable('Ctrl+Alt+Q')).toBe(false);
  });

  it('are shown in the language of the keyboard', () => {
    expect(shown('Ctrl+Shift+E', true)).toBe('Ctrl Maiusc E');
    expect(shown('Ctrl+Shift+E', false)).toBe('Ctrl Shift E');
  });
});
