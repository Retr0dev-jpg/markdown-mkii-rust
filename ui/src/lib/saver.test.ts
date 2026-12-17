import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Note } from './gen/Note';
import { Saver, type SaveState } from './saver';

const note = (id: string, rev: number) => ({ id, rev }) as Note;

function setup(save: (id: string, rev: number, text: string) => Promise<Note>) {
  const log: string[] = [];
  const states = new Map<string, SaveState>();
  const saver = new Saver({
    save: (id, rev, text) => {
      log.push(`${id}:${rev}:${text}`);
      return save(id, rev, text);
    },
    saved: () => {},
    orphan: async (id, text) => void log.push(`orphan ${id}:${text}`),
    changed: (id, state) => states.set(id, state),
    failed: () => {},
  });
  saver.base('a', 1);
  return { saver, log, states };
}

describe('Saver', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it('waits for a pause, then saves the last text once', async () => {
    const { saver, log, states } = setup(async (id, rev) => note(id, rev + 1));
    saver.edit('a', 'u');
    saver.edit('a', 'uno');
    expect(log).toEqual([]);
    await vi.advanceTimersByTimeAsync(400);
    expect(log).toEqual(['a:1:uno']);
    expect(states.get('a')).toBe('saved');
  });

  it('saves what is typed while the previous text is being written', async () => {
    let finish = () => {};
    const { saver, log } = setup((id, rev) => new Promise((done) => (finish = () => done(note(id, rev + 1)))));
    saver.edit('a', 'uno');
    await vi.advanceTimersByTimeAsync(400);
    saver.edit('a', 'due');
    finish();
    await vi.advanceTimersByTimeAsync(400);
    finish();
    await vi.advanceTimersByTimeAsync(0);
    expect(log).toEqual(['a:1:uno', 'a:2:due']);
    expect(saver.idle).toBe(true);
  });

  it('keeps the text and tries again when the archive refuses', async () => {
    let broken = true;
    const { saver, log, states } = setup(async (id, rev) => {
      if (broken) throw { code: 'db' };
      return note(id, rev + 1);
    });
    saver.edit('a', 'uno');
    await vi.advanceTimersByTimeAsync(400);
    expect(states.get('a')).toBe('failed');
    expect(saver.pending('a')).toBe('uno');
    broken = false;
    await vi.advanceTimersByTimeAsync(2000);
    expect(log).toEqual(['a:1:uno', 'a:1:uno']);
    expect(saver.idle).toBe(true);
  });

  it('keeps the text of a locked note without insisting', async () => {
    let locked = true;
    const { saver, log } = setup(async (id, rev) => {
      if (locked) throw { code: 'locked' };
      return note(id, rev + 1);
    });
    saver.edit('a', 'uno');
    await vi.advanceTimersByTimeAsync(60_000);
    expect(log).toHaveLength(1);
    locked = false;
    expect(await saver.flush()).toBe(true);
    expect(log).toHaveLength(2);
  });

  it('gives a text its own note when the original changed', async () => {
    const { saver, log } = setup(async () => {
      throw { code: 'conflict' };
    });
    saver.edit('a', 'uno');
    expect(await saver.flush()).toBe(true);
    expect(log).toEqual(['a:1:uno', 'orphan a:uno']);
  });

  it('saves several notes and one failure does not stop the others', async () => {
    const { saver, log, states } = setup(async (id, rev) => {
      if (id === 'a') throw { code: 'io' };
      return note(id, rev + 1);
    });
    saver.base('b', 7);
    saver.edit('a', 'uno');
    saver.edit('b', 'due');
    expect(await saver.flush()).toBe(false);
    expect(log).toContain('b:7:due');
    expect(states.get('b')).toBe('saved');
    expect(saver.pending('a')).toBe('uno');
  });
});
