/** Shortcuts are written `Ctrl+Shift+E`, in this order: Ctrl, Alt, Shift, key. */

const NAMES: Record<string, string> = { ' ': 'Space', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right' };
const MODIFIERS = ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Dead', 'Process', 'Unidentified'];

export function combination(e: KeyboardEvent): string {
  if (MODIFIERS.includes(e.key)) return '';
  // With Shift a digit becomes a sign that depends on the keyboard, so the place of the key counts.
  const digit = /^Digit(\d)$/.exec(e.code)?.[1];
  const letter = /^[a-z]$/i.test(e.key) ? e.key.toUpperCase() : /^Key([A-Z])$/.exec(e.code)?.[1];
  const key = digit ?? letter ?? NAMES[e.key] ?? (e.key.length === 1 ? e.key.toUpperCase() : e.key);
  return [(e.ctrlKey || e.metaKey) && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+');
}

/** Keys needed to write, to move and to copy. */
const TAKEN = ['C', 'V', 'X', 'A', 'Z', 'Y', 'Enter', 'Backspace', 'Delete', 'Tab', 'Up', 'Down', 'Left', 'Right', 'Home', 'End'];

export function acceptable(shortcut: string): boolean {
  const parts = shortcut.split('+');
  const key = parts.at(-1) ?? '';
  if (/^F\d{1,2}$/.test(key)) return true;
  // Ctrl+Alt is how many keyboards write signs such as @ and the braces.
  if (parts.includes('Ctrl') && parts.includes('Alt')) return false;
  return parts.includes('Ctrl') && !TAKEN.includes(key);
}

export function shown(shortcut: string, italian: boolean): string {
  return shortcut
    .split('+')
    .map((part) => (italian && part === 'Shift' ? 'Maiusc' : part))
    .join(' ');
}
