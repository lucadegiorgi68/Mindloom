# Mindloom: documento di passaggio

Sta in `docs/HANDOFF.md`, insieme a `README.md` (il piano) e `docs/behaviour_spec.md` (la specifica). Aggiornato il 20 dicembre 2026.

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
* Misura reale del testo con le larghezze dei font (`font_metrics.rs`, generato da `tools/font_metrics.html`).
* Formule matematiche e reazioni chimiche: LaTeX tra `\(` e `\)` nel testo del nodo, resa con MathJax 3.2.2 e mhchem inclusi in locale, anteprima dal vivo con i pulsanti Formula e Reaction, SVG controllato in Rust e salvato nel file, export SVG, Markdown (`$...$`) e OPML. Le molecole strutturali sono fuori ambito.
* Colore di sfondo del testo di un nodo: dalla barra formato, tinte tenui o colore libero, con opzione nessuno. Il testo diventa scuro o chiaro per restare leggibile.
* Formattazione del testo: grassetto, corsivo, sottolineato e barrato anche su singole parole, elenchi puntati e numerati (un livello). Il testo resta semplice in `Node::text`; la formattazione sta accanto, in `spans` e `lists` (vedi `rich.rs`). Anche font e dimensione valgono sulle singole parole, e ogni riga ha il suo allineamento (`aligns`): sinistra, centro o destra. L'editor è un elemento `contenteditable` con un `div` per riga.
* Sicurezza dei file: file corrente e "Salva con nome", segno e domanda sulle modifiche non salvate (anche alla chiusura della finestra), scrittura sicura, avviso se il file è cambiato altrove, copia di recupero e file recenti. Le revisioni stanno in `history.rs`, file e copie in `crates/mindmap_io/src/files.rs`, i comandi in `crates/mindmap_api/src/files.rs`. Funzionano solo con `Session::with_files`, usata dal guscio desktop: il dev server non tocca mai i file.
* Riorganizzare i rami: frecce per spostare la selezione, Alt con le frecce per ordine e lato, cambio di lato trascinando oltre il centro, copia, taglia, incolla e duplica di un ramo intero. La logica sta in `crates/mindmap_core/src/branches.rs`, i comandi in `crates/mindmap_api/src/branches.rs`. Il ramo copiato viaggia negli appunti come HTML (attributo `data-mindloom`) e viene controllato quando si incolla.
* Disposizione a raggiera (le mappe vecchie restano a colonne, campo `layout`), punti di controllo sui rami (campo `bend`) e scelta tra ramo organico, punteggiato e dritto. La forma dei rami sta in `crates/mindmap_core/src/curve.rs`, l'arco dei rami principali in `place_arc` di `layout.rs`.
* Forme piene (campo `fill`: vuota, tenue, piena, nel colore del nodo) e icone accanto al testo o sopra (campo `icon`: nome, posto, dimensione). Le 126 icone sono di Lucide 1.94.0, senza modifiche, in `ui/vendor/lucide`; catalogo e gruppi stanno in `crates/mindmap_core/src/icons.rs`, i comandi in `crates/mindmap_api/src/decor.rs`. La UI riceve i disegni dal comando `icons`.
* Note e link web sui nodi (campi `note` e `web`), con un segno dopo il testo (`sign_rects` di `layout.rs`). Controllo degli indirizzi in `crates/mindmap_core/src/notes.rs`, comandi in `crates/mindmap_api/src/notes.rs`. Nell'app li apre il comando `open_link` del guscio, con il plugin Tauri `opener` (MIT o Apache 2.0): la pagina indica solo il nodo, l'indirizzo lo dà Rust.
* Ricerca nei testi, nelle note e negli indirizzi, anche nei rami piegati, senza badare a maiuscole e accenti. La logica sta in `crates/mindmap_core/src/search.rs` (confronto, ordine dei risultati, apertura delle pieghe), i comandi `search` e `reveal` in `crates/mindmap_api/src/search.rs`. La UI disegna gli anelli e segna le parole nella nota con le posizioni date da Rust.
* Larghezza del testo scelta con una maniglia sul bordo del testo (campo `wrap`, in multipli della dimensione del testo, quindi segue A+ e A-). È un limite: le righe vanno a capo tra le parole solo se lo superano. L'a capo sta in `measure` di `crates/mindmap_core/src/content.rs`, la scelta della larghezza in `crates/mindmap_core/src/width.rs`, i comandi `set_text_width` e `preview_text_width` (anteprima durante il trascinamento, senza undo) in `crates/mindmap_api/src/width.rs`.
* Dimensione di tutti i testi con un solo comando, "Text size" nel pannello Map style (campo `text_size` della mappa, 20 se manca). Porta tutti i testi, idee centrali e singole parole comprese, esattamente a quella misura, da 8 a 80. La logica sta in `crates/mindmap_core/src/text_size.rs`, il comando è `set_text_size`.
* Ripulisci toglie spostamenti e curve fatti a mano ma mantiene l'ordine in cui si vedono i rami fratelli, dall'alto in basso su ogni lato (`order_by_height` in `crates/mindmap_core/src/branches.rs`).
* Menu ordinati per argomento: File, Insert e pannello Map style nella barra in alto; pannelli Text, Shape e Branch e menu Add nella barra formato. Un pulsante con `data-popup` apre il riquadro con quell'id (`setPopup` in `ui/app.js`): con `role="menu"` si chiude dopo una scelta, altrimenti resta aperto. I comandi nuovi sull'aspetto della mappa vanno in Map style. Il test `crates/mindmap_api/tests/ui.rs` controlla che pagina e script vadano d'accordo.
* Sfondo del canvas: colore (campo `canvas`, assente se automatico) e trama (campo `pattern`). La logica sta in `crates/mindmap_core/src/canvas.rs`, che dà anche il colore del testo e il disegno della trama, usato uguale da UI ed export SVG. Il comando è `set_canvas`.
* Temi della mappa (campo `theme`, assente se Classic): sei, in `crates/mindmap_core/src/theme.rs`, con i colori di rami e idee centrali, lo sfondo e la trama. Cambiando tema ogni colore della palette passa a quello nella stessa posizione, gli altri restano. I comandi sono `themes` e `set_theme`; la UI prende da Rust anche i colori da proporre per rami e collegamenti.
* Spessore dei rami di tutta la mappa, con il cursore "Branches" nel pannello Map style (campo `thickness`, in percentuale, 100 se manca, da 50 a 200). Sopra 100 il layout lascia più spazio sotto i testi e tra i rami; sotto 100 non cambia. La logica sta in `crates/mindmap_core/src/thickness.rs`, i comandi `set_thickness` e `preview_thickness` (anteprima durante il trascinamento, senza undo) in `crates/mindmap_api/src/width.rs`.
* Ombre di tutta la mappa, "Shadows" nel pannello Map style (campo `shadows`, nessuna se manca): tenui o forti, sotto cornici, immagini e sfondi dei testi. La logica sta in `crates/mindmap_core/src/shadow.rs`, che prepara i filtri SVG usati uguali da UI ed export; ogni elemento della scena indica il suo filtro. Il comando è `set_shadows`.
* Etichette sui rami (campo `label` del nodo a cui il ramo arriva): una riga che segue la curva, scritta con il tasto B, dal pannello Branch o con un doppio clic sul ramo. Tutto sta in `crates/mindmap_core/src/branch_label.rs`: le stesse misure servono al disegno e al layout. `arrange` di `layout.rs` dà i posti dei nodi e, in `runs`, quanto ogni ramo si allunga per la sua etichetta; `layout` ne dà solo i posti. Il tratto aggiunto è in piano dopo la curva di sempre, quindi i rami non si incrociano. UI ed export usano lo stesso tracciato SVG. Il comando è `set_label`.

* Prova Auto fit: interruttore nella barra, valido per la sessione. Dopo un
  ampliamento dei limiti della scena, `ui/auto-fit.js` calcola la vista senza
  ingrandire lo zoom. Test con `node --test ui/auto-fit.test.cjs`.

Prossimo, in quest'ordine:

* Spunte attività.
* Poi auto focus.

Più avanti: export PNG e PDF, template, cartelle.

Non previsto per ora: task board, whiteboard, idee con AI, collaborazione.

## Limiti noti

* Esci dal Dock di macOS e lo spegnimento del computer non chiedono di salvare: la copia di recupero viene proposta al riavvio.
* Le etichette sono misurate con le larghezze reali dei font incorporati. Restano stimati solo i caratteri che quei font non hanno (greco, ideogrammi, emoji).
* Il guscio Tauri è scritto ma finora compilato solo in CI, non sulla macchina dove è stato creato.

## Come riprendere

1. Apri la cartella del progetto con Claude. `CLAUDE.md` viene letto da solo e importa piano, specifica e questo file.
2. Esegui `cargo test` e controlla che i 280 test passino, oppure guarda la CI su GitHub.
3. Avvia il dev server e apri la UI nel browser.
4. Parti dal primo punto di "Prossimo".
