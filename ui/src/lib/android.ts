/** The part of the Android activity that the page can call. */
interface AndroidScreen {
  bars: () => string;
  dark: (on: boolean) => void;
  secret: (on: boolean) => void;
  icon: () => string;
  setIcon: (id: string) => void;
  print: (name: string) => void;
}

const screen = (globalThis as { androidScreen?: AndroidScreen }).androidScreen;

export const systemBars = {
  /** Keeps the page clear of the system bars, which lie over it. */
  follow(): void {
    if (!screen) return;
    const place = () => {
      for (const [i, size] of screen.bars().split(' ').entries()) {
        document.documentElement.style.setProperty(`--bar-${['top', 'right', 'bottom', 'left'][i]}`, `${size}px`);
      }
    };
    addEventListener('bars', place);
    place();
  },
  dark: (on: boolean) => screen?.dark(on),
  secret: (on: boolean) => screen?.secret(on),
};

/** The print service of Android: there the page has no print command of its own. */
export const printer = {
  available: Boolean(screen),
  /** Ends when the system has finished with the sheet, which has to stay in the page until then. */
  print: (name: string) =>
    new Promise<void>((done, failed) => {
      const told = (e: Event) => ((e as CustomEvent<boolean>).detail ? done() : failed(new Error('print')));
      addEventListener('printed', told, { once: true });
      screen?.print(name);
    }),
};

/** The icon of the app in the launcher. The new one appears when the app leaves the screen. */
export const launcherIcon = {
  available: Boolean(screen),
  current: () => screen?.icon() ?? '',
  choose: (id: string) => screen?.setIcon(id),
};
