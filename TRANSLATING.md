# Translate Codexp

The language selection order is `--lang`, `CODEXP_LANG`, an optional text file named `codexp.lang` beside the executable, then `LC_ALL`, `LC_MESSAGES`, `LANG`. Regional variants use their base language. Missing translations fall back to English.

- For interface text, create `locales/fr.json` (replace fr with a lowercase language code). Copy only the keys you have translated from [English](locales/en.json). Keep the keys unchanged. The confirmation key `yes` must be a single lowercase ASCII letter. Keep labels short enough for a 75-column terminal.
- For recipes, create `recipes/fr.json` with the same version and a nonempty subset of full cards from [English](recipes/en.json). Keep IDs and JSON field names in English. Translate the explanations and sample prompts. Leave executable names and command flags intact. The optional sources array is a list of label and URL pairs.
- Build again. The build automatically discovers both directories. Try `cargo run --locked -- --lang fr --help` and `cargo run --locked -- --lang fr recipe tab`. Verify the fallback by opening a card you did not translate.
- Run `python3 tests/catalogs.py`. English and Italian maintain full coverage. Additional languages can start with a single label or card.

Example partial UI file:

```json
{"book": "Recettes", "commands": "Commandes"}
```

For a private collection, export `codexp --json` and edit the file. Set CODEXP_BOOK to load it instead of the embedded catalog. This replaces the entire cookbook. Old Italian field names are accepted on input.
