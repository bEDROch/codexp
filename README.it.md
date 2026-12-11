# Codexp · Codex Experience 0.3.1

[English](README.md) · [Contributi](CONTRIBUTING.md) · [Traduzioni](TRANSLATING.md) · [MIT](LICENSE)

Anteprima indipendente della community, senza affiliazione con OpenAI.
La guida include 34 ricette in italiano e inglese.

## Prova su Linux

**Portatile per Linux x86_64.** Scarica ed estrai l’archivio, poi avvia Codexp dalla cartella estratta. Richiede glibc 2.39 o successiva e libgcc. [Scarica l’archivio](https://github.com/bEDROch/codexp/releases/download/v0.3.1/codexp-0.3.1-linux-x86_64.tar.gz)

```sh
tar -xzf codexp-0.3.1-linux-x86_64.tar.gz
cd codexp-0.3.1-linux-x86_64
./codexp
```

**Pacchetto Arch Linux x86_64.** Scarica il pacchetto senza firma e installalo dalla cartella dei download. [Scarica il pacchetto](https://github.com/bEDROch/codexp/releases/download/v0.3.1/codexp-0.3.1-1-x86_64.pkg.tar.zst)

```sh
sudo pacman -U ./codexp-0.3.1-1-x86_64.pkg.tar.zst
codexp
```

Per verificare il download, salva SHA256SUMS nella stessa cartella ed esegui `sha256sum --ignore-missing -c SHA256SUMS`. [Scarica SHA256SUMS](https://github.com/bEDROch/codexp/releases/download/v0.3.1/SHA256SUMS)

### Compilare dai sorgenti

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
| 5 Update | Controlla le versioni | Mostra copie, stato, anteprima npm, avvio e ricevute |
| 6 Comandi | exec | Legge codex exec --help della versione attiva |

## Gestore aggiornamenti integrato

La CLI selezionata dal PATH, il daemon installato e il server che risponde alle chat possono essere a versioni diverse. Una copia di sistema più vecchia può restare installata anche quando il tuo profilo è aggiornato. Remote Control indica lo stato della connessione.

| Comando | Effetto |
| --- | --- |
| `xp update check` | Mostra versioni, percorsi, connessione e avvio senza consultare npm. |
| `xp update plan` | Cerca la stabile su npm e suggerisce il prossimo passo senza installare. |
| `xp update` oppure `xp update X.Y.Z` | Prepara la versione e chiede conferma prima di attivarla. |
| `xp update restart` | Propone il riavvio del server riconosciuto. |
| `xp update boot` | Spiega il servizio utente e linger. Mantiene invariate le impostazioni. |
| `xp update status [ID] [--watch]` | Mostra la ricevuta o segue il lavoro anche dopo una riconnessione. |
| `xp update confirm [ID]` | Riprende la conferma di una richiesta gestita. |

**Cambiamento dalla 0.2.0** — negli script di monitoraggio usa `xp update check`. Ora `xp update` avvia la procedura guidata. Per check, plan, boot e status singolo puoi usare `--json`.

### Ambito e recupero

* Linux x86_64 con HOME e CODEX_HOME standard, GNU coreutils e /usr/bin/npm. La manutenzione riguarda il launcher npm riconosciuto in ~/.local/bin. Se usi /usr/bin/codex con un profilo esistente, Codexp può proporti una copia personale più recente. Gli altri percorsi restano in sola lettura. Pacman, boot e Remote Control rimangono invariati.
* Il daemon gestito deve essere attivo, con versione installata ed eseguita coincidenti, backend PID, autoUpdateEnabled=false e systemd utente disponibile. Il lavoro prosegue anche se chiudi SSH. Usa un terminale separato, concludi le chat e rispondi `no` alla domanda sui lavori aperti entro dieci minuti dalla preparazione. Con un server diretto resta nel terminale e conferma il riavvio separatamente.
* Sono verificati versione stabile, origine npm, integrità nel lock, eseguibili e identità del processo. I downgrade sono bloccati. Dopo la riconnessione esegui `xp update check`. Il controllo di avvio riconosce le unità utente systemd con codex nel nome che avviano il daemon personale.
* Il comando mostra il percorso della cartella che contiene la ricevuta. **Conserva la cartella stage attiva**. In caso di errore controlla receipt.json e commands.log prima di riprovare. Le versioni potrebbero essere diverse e non viene tentato il ripristino automatico.

## Estensioni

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
