/** The part of the Android activity that the page can call. */
interface AndroidScreen {
  bars: () => string;
  dark: (on: boolean) => void;
  secret: (on: boolean) => void;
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
