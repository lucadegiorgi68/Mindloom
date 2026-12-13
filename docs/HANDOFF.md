# Mindloom: documento di passaggio

Sta in `docs/HANDOFF.md`, insieme a `README.md` (il piano) e `docs/behaviour_spec.md` (la specifica). Aggiornato il 13 dicembre 2026.

## Cos'è

App di mind mapping organico in Rust per macOS e Windows. Progetto personale, clean room: il comportamento è descritto a parole nostre a partire da screenshot di riferimento e tutta la grafica (palette, cornici, icona, nome) è originale.

Il tratto distintivo è il disegno organico: rami che si assottigliano dalla base alla punta, con leggere ondulazioni deterministiche, etichette su sottolineature che continuano il ramo, idea centrale in una cornice a pennarello il cui tratto supera il punto di partenza.

## Decisioni già prese

* Stack UI: Tauri 2 con canvas web (HTML, CSS e JS semplici).
* Logica tutta in Rust, esposta tramite `Session::invoke`.
* Ambito MVP: canvas mind map più export e import. Niente task board né whiteboard.
* Nessuna AI e nessun cloud, solo file locali.
* Nome e grafica originali, nessun branding di terzi.
* Eccezione approvata il 13 dicembre 2026: librerie open source con licenza permissiva, font inclusi, sono ammesse (primo caso: MathJax con mhchem). Dal prodotto di riferimento non si copia mai nulla.
* Uso personale, build non firmate.
* Test su macOS e Windows affidati alla CI di GitHub, non alle macchine locali.
* Priorità estetica: il look organico del disegno.
* Repository GitHub `lucadegiorgi68/mindloom`, copia locale in `C:\Users\think\Documents\GitHub\Mindloom`.

## Stato attuale

Fatto:

* Cornice centrale a pennarello, rami organici rastremati, etichette su sottolineatura.
* Aggiunta figlio e fratello, modifica inline, trascinamento, cambio genitore, comprimi, undo e redo.
* Colore per ramo principale, forme (testo, box, nuvola, fumetto, pennarello), grassetto, corsivo, dimensione.
* Font per nodo, con sette font open source incorporati (licenza SIL Open Font); i nuovi rami ereditano il font del genitore e l'export SVG incorpora solo i font usati.
* Collegamenti tra nodi: linea continua o tratteggiata, frecce (nessuna, fine, inizio, entrambe), colore, seguono i nodi, trascinamento per curvare e per riagganciare, export SVG.
* Idee centrali multiple: albero proprio, colore proprio, trascinamento, collegamento, eliminazione, tutti gli export.
* Modalità scura, auto layout, ripulisci, adatta alla vista, pan e zoom.
* Salva e apri `.mindloom`, export SVG, Markdown, OPML, import OPML.
* Immagini: come nodo (con didascalia) o libere sul canvas, ridimensionamento, incolla, trascina, salvataggio, export SVG.

Prossimo:

* Formule matematiche e reazioni chimiche: LaTeX salvato nel nodo, resa con MathJax e mhchem in SVG incluso in locale, anteprima dal vivo con i pulsanti Formula e Reazione, layout sulla misura reale della formula, SVG salvato nel file `.mindloom`, export SVG e LaTeX in Markdown e OPML. Le molecole strutturali sono fuori ambito.
* Colore di sfondo del testo di un nodo: scelta dalla barra formato con opzione nessuno (predefinita), segue la dimensione del contenuto, salvato nel file e incluso nell'export SVG.
* Misura reale del testo: oggi la larghezza è stimata da una media per font, con un margine.
* Stili di ramo oltre rastremato, punteggiato e dritto, più punti di controllo.
* Sottolineatura, allineamento, note, spunte attività, etichette sui rami.
* Temi, cursore spessore ramo, ombre, sfondo, auto focus.

Più avanti: export PNG e PDF, template, cartelle.

Non previsto per ora: task board, whiteboard, idee con AI, collaborazione.

## Limiti noti

* La larghezza del testo è stimata per font, quindi con testi insoliti, per esempio tutto maiuscolo, le cornici possono risultare un po' lasche o strette.
* Il guscio Tauri è scritto ma finora compilato solo in CI, non sulla macchina dove è stato creato.

## Come riprendere

1. Apri la cartella del progetto con Claude. `CLAUDE.md` viene letto da solo e importa piano, specifica e questo file.
2. Esegui `cargo test` e controlla che i 55 test passino, oppure guarda la CI su GitHub.
3. Avvia il dev server e apri la UI nel browser.
4. Parti dal primo punto di "Prossimo", le formule. La misura reale del testo è collegata: le formule richiedono layout sulla misura reale, quindi conviene farle in sequenza.
