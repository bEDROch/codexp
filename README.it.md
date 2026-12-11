# Codexp · Codex Experience 0.2.0

[English](README.md) · [Contributi](CONTRIBUTING.md) · [Traduzioni](TRANSLATING.md) · [MIT](LICENSE)

Anteprima indipendente della community, senza affiliazione con OpenAI.
La guida include 34 ricette in italiano e inglese.

## Prova su Linux

Con Rust 1.91 o successivo, Cargo, linker C e GNU coreutils esegui

```sh
git clone https://github.com/bEDROch/codexp.git
cd codexp
cargo run --locked --release -- --lang it
```

Per installare il programma nel tuo account usa `cargo install --locked --path .`. Se il nome è libero puoi definire `alias xp=codexp`. Il pacchetto Arch include già il link.

TUI Rust e Ratatui per Linux. Usa `codexp` o `xp`. Il catalogo proviene da file JSON incorporati durante la compilazione, riferito a Codex CLI 0.177.1. La consultazione funziona offline.
I pannelli di stato ed estensioni usano i comandi nel PATH dell'account corrente.
Doctor e i cataloghi dei plugin possono accedere alla rete.

## Terminale

Premi 1–6 oppure Tab. Cerca con /, seleziona con ↑↓, apri con Invio, torna
con Esc ed esci con q. Usa Pagina su/giù per scorrere. Sotto 104 colonne
l'anteprima si sposta sotto la lista. Minimo 45×14, consigliato 75×29 o più.

| Sezione | Prova | Effetto |
| --- | --- | --- |
| 1 Stato | Invio | Rilegge versioni, eseguibile attivo e pacchetti Arch |
| 2 Ricette | /schema | Mostra codice e spiegazione senza eseguirli |
| 3 Estensioni | Plugin installati | Legge nome e abilitazione, senza mostrare configurazioni MCP |
| 4 Doctor | Diagnosi rapida | Esegue la sintesi o le prove di rete |
| 5 Update | Controlla le versioni | Con il componente opzionale esegue codex-update check |
| 6 Comandi | exec | Legge codex exec --help della versione attiva |

Se codex-update non è installato, la scheda Update mostra la guida nativa. Il comando opzionale è esterno al progetto e deve essere affidabile. Per aggiornamento, riavvio o ripresa di una conferma viene chiesto di
premere s. La TUI restituisce poi il terminale a codex-update, mantenendo le
sue conferme. Usa una shell SSH indipendente dalla chat e salva prima i lavori.
Nessuna modifica al boot, a Remote Control o ai pacchetti di sistema.
Gli errori di lettura restano visibili. Una lettura può durare fino a 45 s
per comando. Il pannello Comandi usa l'indice 0.177.1 e recupera l'help dal vivo.

Le Skill locali sono file SKILL.md individuati nelle directory personali
.agents/skills e CODEX_HOME/skills (default ~/.codex/skills), nel percorso
/etc/codex/skills e nelle directory .agents/skills verso la radice del progetto.
Scansione fino a quattro livelli, senza seguire sottocartelle simboliche.
Il client e i plugin possono offrire altre Skill. Usa /skills e /mcp per
confermare cosa vede la singola sessione.

## Esempi

```bash
xp cerca bash
xp ricetta doctor
xp esempio tab-script
xp schema --md
xp --json > mio-ricettario.json
CODEXP_BOOK="$PWD/mio-ricettario.json" xp
xp stato
xp doctor
xp update check
```

Per ChatGPT allega l'export Markdown di una scheda o dell'intero catalogo.
Le ricette sono solo testo, in ogni caso. Per aggiornare il catalogo modifica
la copia JSON e mantieni un id univoco in minuscolo, con cifre o trattini.
Il catalogo non definisce le azioni dei pannelli. Quelle sono fissate in Rust.

## MacBook

Copia il file .command sul Mac, rendilo eseguibile e aprilo dal Finder.
Inserisci un alias SSH oppure utente@host. Puoi anche usare
`ssh -t dev@example.org codexp` sostituendo la destinazione.
Il programma gira sul server Linux. Il Mac non richiede Rust.

## Lingue

Inglese predefinito, italiano automatico con it_IT o it_CH.
Usa `--lang it`, `--lang en` oppure `CODEXP_LANG=it`. I comandi e gli alias
italiani della 0.1 restano disponibili. I campi JSON esportati ora sono in inglese.
Per contribuire vedi [la guida](CONTRIBUTING.md).
