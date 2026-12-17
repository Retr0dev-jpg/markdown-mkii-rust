/** Questions and short messages. One at a time: a new question answers the previous one with no. */

export interface Field {
  key: string;
  label: string;
  kind?: 'text' | 'password' | 'area';
  value?: string;
}

export interface Question {
  title: string;
  text?: string;
  fields?: Field[];
  /** A code to read and to copy. */
  code?: string;
  /** A drawn note. */
  html?: string;
  confirm: string;
  /** `null` leaves only the confirm button. */
  cancel?: string | null;
  danger?: boolean;
  /** A second way to say yes. */
  other?: { label: string; run: () => void };
  /** Runs before closing. What it throws is shown and the dialog stays. */
  act?: (values: Record<string, string>) => Promise<void> | void;
}

class Dialogs {
  current = $state.raw<(Question & { answer: (yes: boolean) => void }) | null>(null);

  ask(question: Question): Promise<boolean> {
    this.close(false);
    return new Promise((resolve) => {
      this.current = { ...question, answer: resolve };
    });
  }

  close(yes: boolean): void {
    const open = this.current;
    this.current = null;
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
