#!/usr/bin/env python3
"""Outside the Psalms, re-cuts the Romanian file so chapters and verses divide like Károli.
Run after usfx_to_zefania.py and shift_romanian_psalms.py: python3 romanian_to_karoli.py Bible_Hungar.xml Romanian.xml"""
import re, sys, xml.etree.ElementTree as ET

def load(f):
    tree = ET.parse(f)
    return tree, {(int(b.get('bnumber')), int(c.get('cnumber'))): c for b in tree.getroot().iter('BIBLEBOOK') for c in b.iter('CHAPTER')}

def verses(c):
    by = {int(v.get('vnumber')): ''.join(v.itertext()).strip() for v in c.findall('VERS')}
    return [by.get(n, '') for n in range(1, max(by, default=0) + 1)]

def by_hand(e):
    """The places where Károli divides verses differently (read from the English files, which divide like the Romanian)."""
    five, six = e[(22, 5)], e[(22, 6)]
    return {
        (9, 20): e[(9, 20)] + [''], (11, 22): e[(11, 22)][:43] + [''] + e[(11, 22)][43:],
        (22, 5): five + six[:3], (22, 6): six[3:],
        (23, 64): [' '.join(e[(23, 64)][:2])] + e[(23, 64)][2:],
        (42, 23): e[(42, 23)] + [''], (43, 1): e[(43, 1)][:38] + [''] + e[(43, 1)][38:],
        (44, 19): e[(44, 19)][:39] + [' '.join(e[(44, 19)][39:])],
        (47, 13): e[(47, 13)][:11] + [' '.join(e[(47, 13)][11:13])] + e[(47, 13)][13:],
    }

_, kc = load(sys.argv[1])
kar = {k: len(verses(c)) for k, c in kc.items()}
tree, chapters = load(sys.argv[2])
ro = {k: verses(c) for k, c in chapters.items()}
new, unsure, keys, i = by_hand(ro), [], sorted(kar), 0
while i < len(keys):
    book, ch = keys[i]
    if book == 19 or keys[i] in new:
        i += 1
        continue
    for size in range(1, 7):
        block = keys[i:i + size]
        if block[-1][0] == book and not any(k in new for k in block) and sum(kar[k] for k in block) == sum(len(ro[k]) for k in block):
            pool = [t for k in block for t in ro[k]]
            for k in block:
                new[k], pool = pool[:kar[k]], pool[kar[k]:]
            i += size
            break
    else:
        unsure.append((book, ch, kar[keys[i]], len(ro[keys[i]])))
        i += 1
# Two verses Károli ends differently: 3 John 14|15 and Revelation 12:18, which the Romanian starts chapter 13 with.
john = ro[(64, 1)]
head, tail = john[13].split(' Pacea', 1)
new[(64, 1)] = john[:13] + [head, 'Pacea' + tail]
sand, rest = ro[(66, 13)][0].split('. ', 1)
new[(66, 12)] = ro[(66, 12)] + [sand + '.']
new[(66, 13)] = [rest] + ro[(66, 13)][1:]
unsure = [u for u in unsure if u[:2] not in [(64, 1), (66, 12)]]
before = ' '.join(t for k in keys if k[0] != 19 for t in ro[k]).split()
after = ' '.join(t for k in keys if k[0] != 19 for t in new.get(k, ro[k])).split()
assert sorted(before) == sorted(after), 'text changed'
for key, c in chapters.items():
    if key in new:
        for v in c.findall('VERS'):
            c.remove(v)
        for n, text in enumerate(new[key], 1):
            if text:
                ET.SubElement(c, 'VERS', vnumber=str(n)).text = text
ET.indent(tree)
tree.write(sys.argv[2], encoding='utf-8', xml_declaration=True)
print('chapters to check (book, chapter, karoli, romanian):', unsure)
