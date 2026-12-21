# Mindloom

App di mind mapping organico in Rust per macOS e Windows. Progetto personale, clean room.

Questo file ha le stesse regole di `CLAUDE.md`: se cambi l'uno, aggiorna anche l'altro.

## Prima di tutto

Leggi questi tre documenti prima di qualsiasi lavoro. Sono l'unica fonte del piano, del comportamento e dello stato attuale:

* `README.md`: il piano e la descrizione delle funzioni.
* `docs/behaviour_spec.md`: la specifica del comportamento.
* `docs/HANDOFF.md`: lo stato attuale, dove sta la logica di ogni funzione, cosa viene dopo.

## Regola clean room (non negoziabile)

* Il comportamento è definito solo da `docs/behaviour_spec.md`, scritta a parole nostre.
* Dal prodotto di riferimento non si copia mai nulla: codice, icone, illustrazioni, font, testi, palette. Grafica, nome e identità visiva restano originali.
* Eccezione approvata il 13 dicembre 2026: si possono usare librerie open source con licenza permissiva, font inclusi (primo caso: MathJax con mhchem). Verifica sempre la licenza prima di aggiungerle. I sette font già incorporati in `ui/fonts` (licenza SIL Open Font) seguono lo stesso criterio.
* Nessun riferimento a prodotti commerciali esistenti nel codice, nei commenti, nei nomi o nelle risorse.
* Se una funzione non è nella specifica, proponila a parole prima di implementarla.

## Struttura

* `crates/mindmap_core`: modello documento, geometria organica, layout, catalogo font, undo e redo. Nessuna UI.
* `crates/mindmap_io`: file `.mindloom`, export SVG, Markdown, OPML, import OPML.
* `crates/mindmap_api`: livello comandi (`Session::invoke`) condiviso da app e dev server.
* `ui/`: HTML, CSS e JS semplici. Disegna la scena restituita da Rust e invia comandi. I font stanno in `ui/fonts`.
* `src-tauri/`: guscio desktop Tauri 2, sottile wrapper di `mindmap_api`.

La logica sta in Rust. La UI non deve contenere regole di documento o di layout.

## Comandi

```
cargo test
cargo run -p mindmap_api --example dev_server
cargo run -p mindmap_io --example sample -- out.svg
```

Il dev server serve la UI su http://127.0.0.1:5173 con la vera logica Rust. Per quasi ogni lavoro basta questo, senza toolchain desktop.

## Convenzioni

* Il disegno organico è deterministico: la stessa mappa deve dare sempre lo stesso risultato. Niente casualità non seminata.
* Ogni gesto dell'utente che modifica il documento è un solo passo di undo.
* Ogni nuova funzione ha almeno un test. Oggi i test sono 280 e devono restare verdi.
* Non rompere il formato `.mindloom` senza un piano di migrazione. Le immagini sono salvate una sola volta nel file, quelle identiche condivise, quelle inutilizzate scartate al salvataggio.
* Per aggiungere un font: file `.woff2` in `ui/fonts`, voce in `crates/mindmap_core/src/fonts.rs`, nomi dei file in `crates/mindmap_io/src/fontdata.rs`, licenza in `ui/fonts/LICENSES.txt`, poi rigenerare `crates/mindmap_core/src/font_metrics.rs` con `tools/font_metrics.html`.
* Per aggiungere un'icona: file `.svg` di Lucide 1.94.0, senza modifiche, in `ui/vendor/lucide` e il suo nome in un gruppo di `crates/mindmap_core/src/icons.rs`.
* Un indirizzo web si apre solo passando da `web_address`, che ne controlla il tipo in `crates/mindmap_core/src/notes.rs`. La UI non apre mai indirizzi letti dalla scena.
* Gli SVG delle formule passano sempre dal controllo in `crates/mindmap_core/src/formula.rs`, anche quando arrivano da un file. Non inserirli mai nella pagina o negli export senza quel controllo.
* Modifiche piccole e mirate, un tema per volta. Spiega cosa hai cambiato e come l'hai verificato.

## Cosa non fare

* Non aggiungere dipendenze pesanti senza chiedere. MathJax 3.2.2 con mhchem sta in `ui/vendor/mathjax`, senza modifiche.
* Non toccare `.github/workflows/ci.yml` o `src-tauri/` senza motivo: il guscio Tauri è stato compilato solo in CI.
* Non introdurre funzioni elencate come "non previste" nella specifica (task board, whiteboard, AI, collaborazione).
* Non firmare le build e non aggiungere servizi cloud.

## Build degli installer

Push su GitHub: il workflow `ci.yml` esegue i test su Ubuntu, macOS e Windows e produce `.dmg`, `.msi` ed `.exe` come artifact. Le build non sono firmate.

## Stile di lavoro

L'utente scrive in italiano. Rispondi in italiano, in modo concreto, senza trattini nel testo discorsivo.
