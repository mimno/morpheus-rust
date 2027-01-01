import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fromBeta, load, toBeta } from '../morpheus.js';

const data = (name) =>
  readFileSync(new URL(`../../tests/data/${name}`, import.meta.url), 'latin1').split('\n');

// The output of the original C program: a word on a line, then its analyses.
for (const language of ['greek', 'latin']) {
  test(`${language} matches the C program`, async () => {
    const analyzer = await load(language, { size: 'full' });
    const plain = (s) => toBeta(s.normalize('NFD').replace(/[\u0304\u0306]/g, ''));
    const lines = data(`${language}.expected`).filter(Boolean);
    const expected = new Map();
    for (let i = 0; i < lines.length; i += 2) {
      const lemmas = [...lines[i + 1].matchAll(/<NL>. (\S+) /g)];
      expected.set(lines[i], lemmas.map((m) => m[1].split(',').pop()));
    }
    assert.ok(expected.size > 200);
    for (const word of data(`${language}.words`).filter(Boolean)) {
      const found = analyzer.analyze(word, { strictCase: true })
        .map((a) => plain(a.lemma)).sort();
      const want = (expected.get(word) ?? [])
        .map((l) => plain(l.replace(/#?\d+$|[_^]/g, ''))).sort();
      assert.deepEqual(found, want, word);
    }
  });
}

test('beta code', () => {
  for (const s of ['μῆνιν ἄειδε θεὰ Πηληϊάδεω Ἀχιλῆος', 'ᾠδή τῷ Ῥόδος Ἆρα ὅς', 'ἀλλ’']) {
    assert.equal(fromBeta(toBeta(s)), s.normalize('NFC'));
  }
  assert.equal(toBeta('Ἀχιλῆος'), '*)axilh=os');
  assert.equal(toBeta('ᾧ'), 'w(=|');
});

test('Greek descriptions', async () => {
  const greek = await load('greek');
  const [man] = greek.analyze('ἀνθρώπους');
  assert.equal(man.lemma, 'ἄνθρωπος');
  assert.equal(man.pos, 'noun');
  assert.deepEqual([man.case, man.number, man.gender], [['accusative'], 'plural', ['masculine']]);
  assert.equal(greek.analyze('a)nqrw/pous')[0].lemma, 'a)/nqrwpos');
  assert.equal(greek.analyze('καὶ')[0].pos, 'conjunction');
  assert.ok(greek.analyze('εἰσελθών').some((a) => a.pos === 'participle' && a.tense === 'aorist'));
  assert.equal(greek.analyze('ανθρωπους').length, 0);
  for (const word of ['Ἄνθρωπος', 'Οὗτος', 'Ὁ', 'Τὸν', 'Αἱ', 'Εἶπον']) {
    const low = word.toLowerCase().normalize('NFC');
    const lemmas = new Set(greek.analyze(word).map((a) => a.lemma));
    assert.ok(greek.analyze(low).length > 0, low);
    for (const a of greek.analyze(low)) assert.ok(lemmas.has(a.lemma), word);
  }
  for (const word of ['ουτος', 'ο', 'ρητωρ', 'Αχιλλευς', 'αυτη', 'ὁ']) {
    assert.ok(greek.analyze(word, { ignoreAccents: true }).length > 0, word);
  }
  assert.ok(greek.analyze('ανθρωπους', { ignoreAccents: true }).length > 0);
  greek.close();
});

test('Latin descriptions', async () => {
  const latin = await load('latin');
  const [loved] = latin.analyze('amabat');
  const { lemma, form, pos, tense, mood, voice, person, number } = loved;
  assert.deepEqual(
    { lemma, form, pos, tense, mood, voice, person, number },
    { lemma: 'amo', form: 'amābat', pos: 'verb', tense: 'imperfect', mood: 'indicative',
      voice: 'active', person: 3, number: 'singular' },
  );
  assert.deepEqual(latin.analyze('amābat'), latin.analyze('amabat'));
  assert.ok(latin.analyze('Virumque').some((a) => a.lemma === 'vir'));
});

test('irregular nouns are not adjectives', async () => {
  const words = {
    greek: [
      ['παῖδες', 'παῖς', 'noun'], ['γυναῖκες', 'γυνή', 'noun'], ['ἑνός', 'εἷς', 'numeral'],
      ['τίνος', 'τίς', 'pronoun'], ['πάντων', 'πᾶς', 'adjective'], ['ἀγαθός', 'ἀγαθός', 'adjective'],
    ],
    latin: [
      ['capite', 'caput', 'noun'], ['deus', 'deus', 'noun'], ['nihil', 'nihil', 'noun'],
      ['alius', 'alius', 'adjective'], ['veteris', 'vetus', 'adjective'],
    ],
  };
  for (const [language, list] of Object.entries(words)) {
    const analyzer = await load(language, { size: 'full' });
    for (const [word, lemma, pos] of list) {
      const found = analyzer.analyze(word).filter((a) => a.lemma === lemma).map((a) => a.pos);
      assert.deepEqual([...new Set(found)], [pos], word);
    }
  }
});

test('odd input', async () => {
  const latin = await load('latin');
  for (const word of ['', ' ', 'xyzzy', 'a b', '語', 'a\nb', '\t', 'a'.repeat(1000), '-', "'", '!']) {
    assert.ok(Array.isArray(latin.analyze(word)), word);
  }
  const greek = await load('greek');
  for (const word of ['', '*', 'Ω', 'ʼ', '’', '語', ')', 'ω'.repeat(300)]) {
    assert.ok(Array.isArray(greek.analyze(word)), word);
  }
});

test('growing', async () => {
  const latin = await load('latin');
  assert.equal(latin.size, 'small');
  const before = latin.analyze('amabat');
  await Promise.all([latin.grow('full'), latin.grow('medium')]);
  assert.equal(latin.size, 'full');
  assert.deepEqual(latin.analyze('amabat'), before);
  await assert.rejects(latin.grow('huge'), RangeError);
  await assert.rejects(load('klingon'), RangeError);
  await assert.rejects(load('latin', { base: 'file:///nowhere/' }));
});
