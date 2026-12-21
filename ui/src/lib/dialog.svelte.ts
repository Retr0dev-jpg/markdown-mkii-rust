/** Questions and short messages. One at a time: a new question answers the previous one with no. */

export interface Field {
  key: string;
  label: string;
  kind?: 'text' | 'password' | 'area';
  value?: string;
  /** May stay empty. */
  optional?: boolean;
  /** The longest text it takes, in characters. */
  max?: number;
}

export interface Question {
  title: string;
  text?: string;
  fields?: Field[];
  /** A code to read and to copy. */
  code?: string;
  /** A drawn note. */
  html?: string;
  /** The drawn text is a few lines, such as the changes of a version: the box is no taller than them. */
  brief?: boolean;
  confirm: string;
  /** `null` leaves only the confirm button. */
  cancel?: string | null;
  danger?: boolean;
  /** A second way to say yes. */
  other?: { label: string; run: () => void };
  /** A line of text that is fetched and shown only when asked for. */
  more?: { label: string; read: () => Promise<string> };
  /** Says how the work of `act` is going. */
  status?: () => string;
  /** Runs before closing. What it throws is shown and the dialog stays. */
  act?: (values: Record<string, string>) => Promise<void> | void;
}

class Dialogs {
  current = $state.raw<(Question & { answer: (yes: boolean) => void }) | null>(null);
  /** The question on the screen came right after another one. */
  follows = false;
  /** Gives the keyboard back to where it was before the question. Set by the question. */
  closed: (() => void) | null = null;
  private left = -Infinity;

  ask(question: Question): Promise<boolean> {
    this.close(false);
    this.follows = performance.now() - this.left < 150;
    return new Promise((resolve) => {
      this.current = { ...question, answer: resolve };
    });
  }

  close(yes: boolean): void {
    const open = this.current;
    if (open) this.left = performance.now();
    this.current = null;
    // At once: the question may stay on the screen a moment more, while it leaves.
    this.closed?.();
    this.closed = null;
    open?.answer(yes);
  }
}

export interface Toast {
  text: string;
  action?: { label: string; run: () => void };
}

class Toasts {
  current = $state.raw<Toast | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** `stay` keeps the message until the next one. */
  say(text: string, options: { action?: Toast['action']; stay?: boolean } = {}): void {
    clearTimeout(this.timer);
    this.current = { text, action: options.action };
    if (!options.stay) this.timer = setTimeout(() => (this.current = null), options.action ? 6000 : 2800);
  }

  hide(): void {
    clearTimeout(this.timer);
    this.current = null;
  }

  /** The button of the message was pressed. */
  act(): void {
    const action = this.current?.action;
    this.hide();
    action?.run();
  }
}

export const dialogs = new Dialogs();
export const toasts = new Toasts();
