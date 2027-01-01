export type Size = 'small' | 'medium' | 'full';
export type Case = 'nominative' | 'genitive' | 'dative' | 'accusative' | 'vocative' | 'ablative';
export type Gender = 'masculine' | 'feminine' | 'neuter';

export interface Analysis {
  lemma: string;
  /** Number that tells apart lemmas with the same spelling. */
  homograph?: number;
  /** The word as analyzed, with known vowel quantities marked. */
  form: string;
  pos:
    | 'noun' | 'adjective' | 'verb' | 'participle' | 'adverb' | 'pronoun' | 'article'
    | 'preposition' | 'conjunction' | 'particle' | 'interjection' | 'numeral';
  tense?: 'present' | 'imperfect' | 'future' | 'aorist' | 'perfect' | 'pluperfect' | 'future perfect';
  mood?:
    | 'indicative' | 'subjunctive' | 'optative' | 'imperative'
    | 'infinitive' | 'participle' | 'gerundive' | 'supine';
  /** 'active', 'middle', 'passive' or 'middle/passive'. */
  voice?: string;
  person?: 1 | 2 | 3;
  number?: 'singular' | 'dual' | 'plural';
  /** More than one if the form does not tell. */
  case?: Case[];
  gender?: Gender[];
  degree?: 'comparative' | 'superlative';
  /** Dialects the form is restricted to; empty if it is not. */
  dialects: string[];
  /** Other properties, by their names in Morpheus: 'enclitic', 'poetic'... */
  features: string[];
  pieces: { preverb: string; augment: string; stem: string; ending: string };
  /** Inflection class in Morpheus. */
  type: string;
}

export interface Analyzer {
  readonly language: 'greek' | 'latin';
  readonly size: Size;
  /** All analyses of a word; an empty list if there are none. */
  analyze(word: string, options?: { ignoreAccents?: boolean; strictCase?: boolean }): Analysis[];
  /** Load more stems. Analysis can go on meanwhile. */
  grow(size?: Size): Promise<Analyzer>;
  close(): void;
}

export function load(
  language: 'greek' | 'latin',
  options?: { size?: Size; base?: string },
): Promise<Analyzer>;
export function toBeta(unicode: string): string;
export function fromBeta(beta: string): string;
