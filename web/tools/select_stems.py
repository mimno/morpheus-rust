"""Chooses the lemmas for the small and medium packs.

usage: select_stems.py LANGUAGE INDEX_FOLDER BUDGET < attributions > lemmas

The attributions are written by examples/entries.rs: a word and, separated by
tabs, the lemmas that its analyses need. LANGUAGE.train has the counts of the
words. The small pack gets the lemmas with the most running words for their
size, up to a total size of BUDGET. The medium pack gets what is left of those
that are needed at least 3 times. Reports how well this does on LANGUAGE.test.
"""
import collections, sys

language, index, budget = sys.argv[1], sys.argv[2], int(sys.argv[3])
sys.stdin.reconfigure(encoding='latin1')
sys.stdout.reconfigure(encoding='latin1')


def read_counts(name):
    lines = (line.split('\t') for line in open(f'{language}.{name}'))
    return {word: int(n) for word, n in lines}


counts = read_counts('train')
words, needed = [], {}
for line in sys.stdin:
    word, *needs = line.rstrip('\n').split('\t')
    needs = [n for n in needs if n]
    needed[word] = needs
    if needs and word in counts:
        words.append((counts[word], needs))

# Size of a lemma: 3, and 1 for each of its entries in the indices.
size = collections.defaultdict(lambda: 3)
for name in ('nomind', 'vbind'):
    for line in open(f'{index}/{name}', encoding='latin1'):
        for entry in line.rstrip('\n').split(' ')[1:]:
            if ':' in entry:
                size[entry.split(':')[1]] += 1


def choose(value):
    chosen, total = set(), 0
    for lemma in sorted(value, key=lambda l: (-value[l] / size[l], l)):
        total += size[lemma]
        if total > budget:
            break
        chosen.add(lemma)
    return chosen


uses = collections.Counter()
for n, needs in words:
    for lemma in needs:
        uses[lemma] += n
chosen = choose(uses)
# A word counts only if all its analyses are found. So a lemma is worth less if
# the words that need it also need others that are not chosen.
for _ in range(3):
    value = collections.Counter()
    for n, needs in words:
        missing = [lemma for lemma in needs if lemma not in chosen]
        for lemma in needs:
            value[lemma] += n if not missing or missing == [lemma] else n / (2 * len(missing))
    chosen = choose(value)

medium = chosen | {lemma for lemma in uses if uses[lemma] >= 3}
test = read_counts('test')
total = sum(test.values())
for name, pack in ('small', chosen), ('medium', medium), ('full', None):
    some = same = 0
    for word, n in test.items():
        needs = needed[word]
        # Listed compound verbs, with a @, matter only for the lemma's spelling.
        some += n * any(pack is None or l in pack for l in needs if l[0] != '@')
        same += n * (bool(needs) and (pack is None or pack.issuperset(needs)))
    print(f'{language} {name}: of {total} words, {100 * some / total:.2f}% analyzed,',
          f'{100 * same / total:.2f}% with all analyses', file=sys.stderr)

for lemma in sorted(medium):
    print(lemma, 0 if lemma in chosen else 1, sep='\t')
