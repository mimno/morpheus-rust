// Morphological analysis of Ancient Greek and Latin. See README.md.

const SIZES = ['small', 'medium', 'full'];
const text = new TextDecoder('latin1');

// ---- Greek letters -------------------------------------------------------

const BETA = 'abgdezhqiklmncoprstufxyw';
const GREEK = 'αβγδεζηθικλμνξοπρστυφχψω';
const MARKS = {
  ')': '\u0313', '(': '\u0314', '+': '\u0308', '/': '\u0301', '\\': '\u0300',
  '=': '\u0342', '|': '\u0345', '_': '\u0304', '^': '\u0306',
};
const MARK_ORDER = ')(+/\\=|'; // the order in which they are written in beta code
const TO_BETA = { ς: 's' };
for (let i = 0; i < 24; i++) TO_BETA[GREEK[i]] = BETA[i];
for (const m of MARK_ORDER) TO_BETA[MARKS[m]] = m;

/** Convert Greek text in Unicode to beta code. */
export function toBeta(s) {
  return s.normalize('NFD').replace(/(\p{L})(\p{M}*)/gu, (all, letter, marks) => {
    const low = letter.toLowerCase();
    if (!TO_BETA[low]) return all;
    const m = [...marks].map((c) => TO_BETA[c] ?? '')
      .sort((a, b) => MARK_ORDER.indexOf(a) - MARK_ORDER.indexOf(b)).join('');
    if (low === letter) return TO_BETA[low] + m;
    return '*' + m.replace('|', '') + TO_BETA[low] + (m.includes('|') ? '|' : '');
  });
}

/** Greek without breathings: try both on an initial vowel. */
function breathings(s) {
  const m = /^(\*?)([ae]i|[aeou]u|oi|ui|[aehiouw]|r)(?![a-z]*[)(])/.exec(s);
  if (!m || s.slice(m[0].length).match(/^[+/\\=|]*[)(]/) || /^\*[+/\\=|]*[)(]/.test(s)) return [s];
  const rest = s.slice(m[0].length);
  return (m[2] === 'r' ? '(' : ')(').split('').map((b) =>
    m[1] ? `*${b}${m[2]}${rest}` : m[2] + b + rest);
}

const uncapitalize = (s, greek) =>
  greek ? s.replace(/^\*([)(+/\\=]*)([aeiou](?:[iu](?![+)(/\\=]))?|[a-z])/, '$2$1') : s[0].toLowerCase() + s.slice(1);

/** Convert beta code to Unicode. */
export function fromBeta(s) {
  const marks = (m) => [...m].map((c) => MARKS[c]).join('');
  return s
    .replace(/(\*?)([)(+/\\=|]*)([a-z])([)(+/\\=|_^]*)/g, (all, star, before, letter, after) => {
      const i = BETA.indexOf(letter);
      if (i < 0) return all;
      if (!star) return marks(before) + GREEK[i] + marks(after);
      return GREEK[i].toUpperCase() + marks(before + after);
    })
    .replace(/σ(?![\p{L}\p{M}'’])/gu, 'ς')
    .normalize('NFC');
}

const fromLatin = (s) =>
  s.replace(/[_^]/g, (c) => MARKS[c]).normalize('NFC');

const toLatin = (s) =>
  s.replace(/[æÆœŒ]/g, (c) => ({ æ: 'ae', Æ: 'Ae', œ: 'oe', Œ: 'Oe' })[c])
    .normalize('NFD').replace(/\p{M}/gu, '');

// ---- descriptions --------------------------------------------------------

const TENSES = { 1: 'present', 10: 'imperfect', 3: 'future', 12: 'aorist', 5: 'perfect', 6: 'pluperfect', 15: 'future perfect' };
const MOODS = [, 'indicative', 'subjunctive', 'optative', 'imperative', 'infinitive', 'participle', 'gerundive', 'supine'];
const VOICES = ['active', 'middle', 'passive'];
const PERSONS = { 1: 1, 2: 2, 4: 3 };
const NUMBERS = { 1: 'singular', 2: 'dual', 4: 'plural' };
const CASES = ['nominative', 'genitive', 'dative', 'accusative', 'vocative', 'ablative'];
const GENDERS = ['masculine', 'feminine', 'neuter'];
const DEGREES = [, 'comparative', 'superlative'];

// Parts of speech that the name of the stem type gives away.
const CLASSES = {
  adverb: 'adverb', conj: 'conjunction', connect: 'conjunction', prep: 'preposition',
  particle: 'particle', expletive: 'particle', article: 'article', exclam: 'interjection',
  numeral: 'numeral', demonstr: 'pronoun', indef: 'pronoun', interrog: 'pronoun',
  relative: 'pronoun', reflex: 'pronoun',
};

// Irregular declensions that Morpheus marks as those of nouns and adjectives
// both. Their words are nouns, but for a few.
const IRREGULAR_NOUNS = new Set(['irreg_decl3', 'irreg_nom2', 'irreg_nom3']);
const EXCEPTIONS = {
  'ei(=s': 'numeral', 'ti/s': 'pronoun', tis: 'pronoun', 'dei=na': 'pronoun',
  alter: 'adjective', alius: 'adjective',
  nihil: 'noun', nil: 'noun', fas: 'noun', nefas: 'noun',
};

function partOfSpeech(kind, type, form, lemma) {
  if (kind === 'v') return form.mood === 'participle' ? 'participle' : 'verb';
  const name = type.split(',')[0];
  const exception = EXCEPTIONS[lemma.replace(/[_^]/g, '')];
  if (exception && kind === 'a') return exception;
  if (IRREGULAR_NOUNS.has(name)) return 'noun';
  if (CLASSES[name]) return CLASSES[name];
  if (/pron/.test(name)) return 'pronoun';
  return kind === 'a' ? 'adjective' : 'noun';
}

function describe(line, show) {
  const [lemma, form, preverb, augment, stem, ending, bits, kind, dialects, features, type] =
    line.split('\t');
  const field = (shift, width) => (bits >> shift) & ((1 << width) - 1);
  const names = (list, set) => list.filter((_, i) => (set >> i) & 1);
  const list = (s) => s.split(' ').filter(Boolean);
  const [, name, homograph] = /^(.*?)(?:#?(\d+))?$/.exec(lemma);
  const a = { lemma: show(name), form: show(form) };
  if (homograph) a.homograph = +homograph;
  const grammar = {
    tense: TENSES[field(7, 4)],
    mood: MOODS[field(3, 4)],
    voice: names(VOICES, field(0, 3)).join('/'),
    person: PERSONS[field(11, 3)],
    number: NUMBERS[field(14, 3)],
    case: names(CASES, field(17, 6)),
    gender: names(GENDERS, field(25, 4)),
    degree: DEGREES[field(23, 2)],
  };
  a.pos = partOfSpeech(kind, type, grammar, name);
  for (const [k, v] of Object.entries(grammar)) if (v?.length !== 0 && v) a[k] = v;
  a.dialects = list(dialects);
  a.features = list(features);
  a.pieces = { preverb, augment, stem, ending };
  for (const [k, v] of Object.entries(a.pieces)) a.pieces[k] = show(v);
  a.type = type;
  return a;
}

// ---- loading -------------------------------------------------------------

async function fetchBytes(base, name) {
  const url = new URL(name, base);
  if (url.protocol === 'file:') {
    const { readFile } = await import(/* @vite-ignore */ /* webpackIgnore: true */ 'node:fs/promises');
    return readFile(url);
  }
  const response = await fetch(url);
  if (!response.ok) throw new Error(`morpheus: ${response.status} for ${url}`);
  return new Uint8Array(await response.arrayBuffer());
}

// Unlike timers, messages are not delayed when there are many in a row.
const nextTask = () => new Promise((done) => {
  const { port1, port2 } = new MessageChannel();
  port1.onmessage = () => { port1.close(); done(); };
  port2.postMessage(0);
});

const modules = new Map();

function wasm(base) {
  if (!modules.has(base)) {
    const ready = fetchBytes(base, 'morpheus.wasm')
      .then((bytes) => WebAssembly.instantiate(bytes, {}))
      .then(({ instance }) => instance.exports);
    ready.catch(() => modules.delete(base));
    modules.set(base, ready);
  }
  return modules.get(base);
}

class Analyzer {
  #wasm; #handle = 0; #base; #level = 0; #growing = Promise.resolve(); #cache = new Map();

  constructor(language, base) {
    this.language = language;
    this.#base = base;
  }

  /** The stems that are loaded: 'small', 'medium' or 'full'. */
  get size() {
    return SIZES[this.#level - 1];
  }

  /** Load more stems. Analysis goes on with those there are until then. */
  grow(size = 'full') {
    const want = SIZES.indexOf(size) + 1;
    if (!want) return Promise.reject(new RangeError(`morpheus: no size '${size}'`));
    const step = async () => {
      if (want <= this.#level) return this;
      const levels = [];
      for (let n = this.#level + 1; n <= want; n++) levels.push(n);
      const packs = levels.map((n) => fetchBytes(this.#base, `${this.language}-${n}.bin`));
      const [exports, ...data] = await Promise.all([wasm(this.#base), ...packs]);
      this.#wasm = exports;
      for (let pack of data) {
        if (!this.#level) {
          const end = 4 + new DataView(pack.buffer, pack.byteOffset).getUint32(0, true);
          const base = await this.#unpack(pack.subarray(4, end));
          this.#handle = exports.open(this.language === 'latin' ? 1 : 0, base);
          if (!this.#handle) throw new Error('morpheus: damaged data');
          pack = pack.subarray(end);
        }
        if (!exports.add(this.#handle, await this.#unpack(pack))) {
          throw new Error('morpheus: damaged data');
        }
        this.#level++;
        this.#cache.clear();
      }
      return this;
    };
    // One at a time, and a failure does not get in the way of the next try.
    const result = this.#growing.then(step);
    this.#growing = result.catch(() => {});
    return result;
  }

  /** Decode a file, with pauses so that the page can go on. */
  async #unpack(bytes) {
    const work = this.#wasm.unpack(this.#put(bytes), bytes.length);
    if (!work) throw new Error('morpheus: damaged data');
    let pause = performance.now() + 10;
    while (!this.#wasm.step(work, 4096)) {
      if (performance.now() < pause) continue;
      await nextTask();
      pause = performance.now() + 10;
    }
    return work;
  }

  #put(bytes) {
    const p = this.#wasm.alloc(bytes.length);
    new Uint8Array(this.#wasm.memory.buffer, p, bytes.length).set(bytes);
    return p;
  }

  /**
   * All analyses of a word; an empty list if there are none. Greek can be in
   * Unicode or beta code.
   */
  analyze(word, { ignoreAccents = false, strictCase = false } = {}) {
    if (!this.#handle) throw new Error('morpheus: not loaded');
    const greek = this.language === 'greek';
    let s = word.trim().replace(/[’ʼ᾽᾿‘]/g, "'");
    const unicode = greek && /[^\0-\x7f]/.test(s);
    s = greek ? toBeta(s) : toLatin(s);
    if (!s || /[^\x21-\x7e]/.test(s)) return [];
    const options = (ignoreAccents ? 1 : 0) | (strictCase ? 2 : 0);
    const show = !greek ? fromLatin : unicode ? fromBeta : (x) => x;
    let forms = greek && ignoreAccents ? breathings(s) : [s];
    // A capital may be there only because a sentence starts.
    if (!strictCase) forms = forms.flatMap((f) => [f, uncapitalize(f, greek)]);
    const lines = new Set(forms.flatMap((f) => this.#lines(f, options)));
    return [...lines].map((line) => describe(line, show));
  }

  #lines(s, options) {
    const key = `${options}${s}`;
    let lines = this.#cache.get(key);
    if (lines === undefined) {
      const bytes = Uint8Array.from(s, (c) => c.charCodeAt(0));
      const p = this.#wasm.analyze(this.#handle, this.#put(bytes), bytes.length, options);
      const memory = this.#wasm.memory.buffer;
      const length = new DataView(memory).getUint32(p, true);
      lines = text.decode(new Uint8Array(memory, p + 4, length)).split('\n').filter(Boolean);
      if (this.#cache.size >= 5000) this.#cache.clear();
      this.#cache.set(key, lines);
    }
    return lines;
  }

  /** Free the memory. */
  close() {
    if (this.#handle) this.#wasm.close(this.#handle);
    this.#handle = 0;
    this.#level = 0;
  }
}

/**
 * Load an analyzer for 'greek' or 'latin'.
 * `base` is the address of the folder with the data files.
 */
export async function load(language, { size = 'small', base = new URL('./dist/', import.meta.url).href } = {}) {
  if (language !== 'greek' && language !== 'latin') {
    throw new RangeError(`morpheus: no language '${language}'`);
  }
  return new Analyzer(language, base).grow(size);
}
