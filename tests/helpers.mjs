// The steps shared by the tests. `session.page` changes when the app starts again.
import { join } from 'node:path';

import { launch, newFolder, removeFolder } from './driver.mjs';

export async function open(hooks) {
  const dir = newFolder();
  const errors = [];
  const session = { dir, errors };
  const start = async () => {
    session.app = await launch(dir, errors);
    session.page = session.app.page;
  };
  await start();

  hooks.after(async () => {
    await session.app.kill();
    await removeFolder(dir);
  });
  // A picture of each failure, when a folder for them is given.
  hooks.afterEach(async (context) => {
    const shots = process.env.MKII_SHOTS;
    if (shots && !context.passed) await session.page.screenshot({ path: join(shots, `${context.name.slice(0, 30)}.png`) }).catch(() => {});
  });

  const press = (keys) => session.page.keyboard.press(keys);
  const saved = () => session.page.waitForFunction(() => document.querySelector('.stat .sv')?.textContent.trim() === 'Salvato');
  return Object.assign(session, {
    start,
    press,
    saved,
    restart: async () => {
      await session.app.close();
      await start();
    },
    editor: () => session.page.locator('.cm-content'),
    text: () => session.page.evaluate(() => [...document.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n')),
    titles: () => session.page.locator('.card .ct').allTextContents(),
    toast: (words) => session.page.locator('.toast', { hasText: words }).waitFor(),
    button: (name) => session.page.getByRole('button', { name, exact: true }),
    menu: (name) => session.page.getByRole('menuitem', { name }),
    create: async (words) => {
      await press('Control+n');
      await session.page.waitForFunction(() => document.activeElement?.classList.contains('cm-content'));
      await press('Control+a');
      await session.page.keyboard.insertText(words);
      await saved();
    },
    open: async (title) => {
      await session.page.locator('.card', { has: session.page.locator('.ct', { hasText: title }) }).first().click();
      await session.page.waitForFunction((t) => document.querySelector('.card.on .ct')?.textContent.includes(t), title);
    },
    run: async (command) => {
      await press('Control+p');
      await session.page.locator('.spot input').fill(command);
      await session.page.locator('.ri.on', { hasText: command }).waitFor();
      await press('Enter');
    },
  });
}
