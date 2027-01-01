# Morpheus for the web

Morphological analysis of Ancient Greek and Latin in the browser, without a
server. It is the Rust program compiled to WebAssembly, with a choice of stems
that covers as many running words as possible for the size of the download.

```js
import { load } from './morpheus.js';

const greek = await load('greek');
greek.analyze('ἔλυσεν')[0];
// { lemma: 'λύω', form: 'ἔλῡσεν', pos: 'verb', tense: 'aorist', mood: 'indicative',
//   voice: 'active', person: 3, number: 'singular', dialects: [], features: ['nu_movable'],
//   pieces: { preverb: '', augment: 'ἐ', stem: 'λῡς', ending: 'εν' }, type: 'aor1,reg_conj' }

greek.grow('full'); // get the rare words too, in the background
```

Serve `morpheus.js` and `dist` next to each other; nothing has to be built.
`index.html` is a demo: `python3 -m http.server` and open <http://localhost:8000>.

## Size and coverage

Share of running words in Perseus texts that were not used to choose the stems
(1.76 million Greek and 0.69 million Latin words, from a fifth of the works):

| | stems, KB | words analyzed | with all analyses |
|---|---:|---:|---:|
| Greek `small` (default) | 176 | 97.6% | 97.1% |
| Greek `medium` | 271 | 98.5% | 98.3% |
| Greek `full` | 574 | 99.2% | 99.2% |
| Latin `small` (default) | 73 | 97.2% | 96.6% |
| Latin `medium` | 125 | 98.1% | 98.0% |
| Latin `full` | 245 | 98.6% | 98.6% |

"With all analyses" means the same ones as with all stems of Morpheus. That a
word has an analysis does not mean that the right one is there.

To this come `morpheus.wasm`, once for both languages (160 KB, or 61 KB if the
server compresses it with Brotli, 72 KB with gzip), and `morpheus.js` (11 KB, or
4 KB compressed). The stems are compressed already, more than Brotli would.

## API

- `load(language, { size, base })` → promise of an analyzer. `language` is
  `'greek'` or `'latin'`, `size` is `'small'`, `'medium'` or `'full'`, and `base`
  is the address of the data if it is not `dist` next to the script.
- `analyzer.analyze(word, { ignoreAccents, strictCase })` → list of analyses,
  empty if there are none; `morpheus.d.ts` describes them. Greek may be in Unicode
  or beta code, and the answer is in the same. Macrons in Latin are ignored.
  - With `ignoreAccents`, Greek accents may be missing or wrong, and breathings
    may be missing.
  - A capitalized word is also looked up without the capital, unless `strictCase`
    is set.
- `analyzer.grow(size)` → promise; adds stems. `analyze` works meanwhile.
- `analyzer.close()` frees the memory.
- `toBeta(text)` and `fromBeta(text)` convert Greek.

Loading takes about half a second for Greek and 0.2 for Latin on a fast laptop,
in short slices so that the page keeps responding (in Chrome, the longest pause was
70 ms). A word takes well
under a millisecond on average.

## Building

`tools/build.sh` makes `dist`, and `npm test` tests it. The stems of each size are
listed in `tools/*.lemmas.gz`. `tools/count.py` and `tools/select_stems.py` made
these lists from the Perseus texts: a stem is worth the running words that it
completes, per unit of size.

License: as in [the main README](../README.md#copyright-and-license).
