# Mindloom: documento di passaggio

Nel repository sta in `docs/handoff.md`, insieme a `README.md` (il piano) e `docs/behaviour_spec.md` (la specifica).

## Cos'è

App di mind mapping organico in Rust per macOS e Windows. Progetto personale, clean room: il comportamento è descritto a parole nostre a partire da screenshot di riferimento e tutta la grafica (palette, cornici, icona, nome) è originale.

Il tratto distintivo è il disegno organico: rami che si assottigliano dalla base alla punta, con leggere ondulazioni deterministiche, etichette su sottolineature che continuano il ramo, idea centrale in una cornice a pennarello il cui tratto supera il punto di partenza.

## Decisioni già prese

* Stack UI: Tauri 2 con canvas web (HTML, CSS e JS semplici).
* Logica tutta in Rust, esposta tramite `Session::invoke`.
* Ambito MVP: canvas mind map più export e import. Niente task board né whiteboard.
* Nessuna AI e nessun cloud, solo file locali.
* Nome e grafica originali, nessun branding di terzi.
* Uso personale, build non firmate.
* Test su macOS e Windows affidati alla CI di GitHub, non alle macchine locali.
* Priorità estetica: il look organico del disegno.
* Repository GitHub `lucadegiorgi68/mindloom`, copia locale in `C:\Users\think\Documents\GitHub\Mindloom`.

## Stato attuale

Fatto:

* Cornice centrale a pennarello, rami organici rastremati, etichette su sottolineatura.
* Aggiunta figlio e fratello, modifica inline, trascinamento, cambio genitore, comprimi, undo e redo.
* Colore per ramo principale, forme (testo, box, nuvola, pennarello), grassetto, corsivo, dimensione.
* Modalità scura, auto layout, ripulisci, adatta alla vista, pan e zoom.
* Salva e apri `.mindloom`, export SVG, Markdown, OPML, import OPML.
* Immagini: come nodo (con didascalia) o libere sul canvas, ridimensionamento, incolla, trascina, salvataggio, export SVG.

Prossimo:

* Misura reale del testo (oggi stimata a 0,56 em per carattere).
* Stili di ramo oltre rastremato, punteggiato e dritto, più punti di controllo.
* Sottolineatura, allineamento, note, spunte attività, etichette sui rami.
* Temi, cursore spessore ramo, ombre, sfondo, auto focus.

Più avanti: export PNG e PDF, template, cartelle.

Non previsto per ora: task board, whiteboard, idee con AI, collaborazione.

## Limiti noti

* La larghezza del testo è stimata, quindi con font molto larghi o stretti le cornici possono risultare un po' lasche.
* Il guscio Tauri è scritto ma finora compilato solo in CI, non sulla macchina dove è stato creato.

## Come riprendere

1. Clona il repository, oppure fai un fork sul tuo account GitHub personale.
2. Metti `CLAUDE.md` nella radice e questo file in `docs/handoff.md`.
3. Esegui `cargo test` e controlla che i 25 test passino.
4. Avvia il dev server e apri la UI nel browser.
5. Parti dal primo punto di "Prossimo", la misura reale del testo.
