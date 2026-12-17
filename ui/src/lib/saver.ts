/**
 * Saves the texts typed by the user. A text leaves the queue only when the archive has it: if saving fails it
 * stays here and is tried again, so nothing typed is ever dropped.
 */
import type { Note } from './gen/Note';

export type SaveState = 'saved' | 'pending' | 'failed';

export interface SaverEvents {
  save: (id: string, rev: number, text: string) => Promise<Note>;
  saved: (note: Note) => void;
  /** The note changed or disappeared under the text: the text must go somewhere else. */
  orphan: (id: string, text: string) => Promise<void>;
  changed: (id: string, state: SaveState) => void;
  failed: (id: string, error: unknown) => void;
}

const code = (error: unknown): string => (error as { code?: string } | null)?.code ?? '';

export class Saver {
  private texts = new Map<string, string>();
  private revs = new Map<string, number>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running: Promise<boolean> | null = null;
  private retries = 0;

  constructor(
    private events: SaverEvents,
    private delay = 400,
  ) {}

  /** The revision the next text is based on. Called when a note is opened or changed by another command. */
  base(id: string, rev: number): void {
    this.revs.set(id, rev);
  }

  edit(id: string, text: string): void {
    this.texts.set(id, text);
    this.events.changed(id, 'pending');
    this.schedule(this.delay);
  }

  /** The text not saved yet, if any. */
  pending(id: string): string | undefined {
    return this.texts.get(id);
  }

  get idle(): boolean {
    return this.texts.size === 0;
  }

  forget(id: string): void {
    this.texts.delete(id);
    this.revs.delete(id);
  }

  /** Saves everything now. Returns whether nothing is left to save. */
  async flush(): Promise<boolean> {
    clearTimeout(this.timer);
    // A text can be typed while the previous one is being written, so one round may not be enough.
    for (let round = 0; round < 3 && !this.idle; round++) {
      this.running ??= this.run().finally(() => (this.running = null));
      if (!(await this.running)) break;
    }
    return this.idle;
  }

  private schedule(delay: number): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.flush(), delay);
  }

  /** Tries each text once. Returns whether all of them went in. */
  private async run(): Promise<boolean> {
    let clean = true;
    let failed = false;
    for (const [id, text] of [...this.texts]) {
      try {
        const note = await this.events.save(id, this.revs.get(id) ?? 0, text);
        this.revs.set(id, note.rev);
        this.retries = 0;
        this.settle(id, text);
        this.events.saved(note);
      } catch (error) {
        if (code(error) === 'conflict' || code(error) === 'not_found') {
          try {
            await this.events.orphan(id, text);
            this.settle(id, text);
            continue;
          } catch (again) {
            error = again;
          }
        }
        // While the protected notes are locked the text waits here, and goes after the unlock.
        failed ||= code(error) !== 'locked';
        clean = false;
        this.events.changed(id, 'failed');
        this.events.failed(id, error);
      }
    }
    if (failed) this.schedule(Math.min(30_000, 2_000 * 2 ** this.retries++));
    return clean;
  }

  private settle(id: string, text: string): void {
    if (this.texts.get(id) === text) {
      this.texts.delete(id);
      this.events.changed(id, 'saved');
    } else {
      this.schedule(this.delay);
    }
  }
}
