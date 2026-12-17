/** The notes of a new archive. They show what can be written and link to each other. */
import type { Lang } from './gen/Lang';

const it = [
  `# Appunti di analisi

## Integrale di Gauss

La funzione $e^{-x^2}$ non ha una primitiva elementare, ma il suo integrale su tutta la retta è noto:

$$
\\int_{-\\infty}^{+\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}
$$

> Si dimostra passando alle coordinate polari.

Torna a [[Benvenuto in Markdown MkII]].
`,
  `# Benvenuto in Markdown MkII

Scrivi in **Markdown** e leggi subito il risultato. Tutto resta sul tuo dispositivo: *niente cloud, nessun account*.

## Prova subito

- [x] Apri una nota dall’elenco
- [ ] Cambia questo testo e guarda l’anteprima
- [ ] Cerca una nota o un comando
- [ ] Spunta un’attività direttamente dall’anteprima

> [!NOTE] Note collegate
> Con le doppie parentesi quadre colleghi le note tra loro, per esempio [[Appunti di analisi]].

## Tabelle

| Vista | Quando usarla |
| --- | --- |
| Scrivi | Solo testo, senza distrazioni |
| Affianca | Testo e anteprima insieme |
| Leggi | Solo il documento finito |
| Lavagna | Le attività, una colonna per titolo |

## Formule e diagrammi

Le formule LaTeX vanno nel testo, come $E = mc^2$, oppure in un blocco. I diagrammi si scrivono con Mermaid:

\`\`\`mermaid
flowchart LR
  A[Scrivi] --> B{Privata?}
  B -- Sì --> C[Nota protetta]
  B -- No --> D[Archivio]
\`\`\`

## Codice

\`\`\`rust
fn main() {
    let nome = "MkII";
    println!("Ciao, {nome}");
}
\`\`\`

Puoi anche ==evidenziare==, ~~barrare~~ o usare un #tag nel testo.
`,
];

const en = [
  `# Calculus notes

## Gaussian integral

The function $e^{-x^2}$ has no elementary antiderivative, but its integral over the whole line is known:

$$
\\int_{-\\infty}^{+\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}
$$

> The proof uses polar coordinates.

Back to [[Welcome to Markdown MkII]].
`,
  `# Welcome to Markdown MkII

Write in **Markdown** and read the result right away. Everything stays on your device: *no cloud, no account*.

## Try it now

- [x] Open a note from the list
- [ ] Change this text and watch the preview
- [ ] Search a note or a command
- [ ] Tick a task right in the preview

> [!NOTE] Linked notes
> Double square brackets link notes to each other, for example [[Calculus notes]].

## Tables

| View | When to use it |
| --- | --- |
| Write | Only the text, without distractions |
| Split | Text and preview together |
| Read | Only the finished document |
| Board | The tasks, one column for each heading |

## Formulas and diagrams

LaTeX formulas go in the text, like $E = mc^2$, or in a block. Diagrams are written with Mermaid:

\`\`\`mermaid
flowchart LR
  A[Write] --> B{Private?}
  B -- Yes --> C[Protected note]
  B -- No --> D[Archive]
\`\`\`

## Code

\`\`\`rust
fn main() {
    let name = "MkII";
    println!("Hello, {name}");
}
\`\`\`

You can also ==highlight==, ~~strike~~ or use a #tag in the text.
`,
];

export const welcome = (lang: Lang): string[] => (lang === 'it' ? it : en);
