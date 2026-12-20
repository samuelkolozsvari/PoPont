#!/usr/bin/env python3
"""Makes copies in ./fixed whose verse numbers follow the Karoli Bible. Originals are only read."""
import re, os, xml.etree.ElementTree as ET
os.chdir(os.path.dirname(os.path.abspath(__file__)))
KAR, ENG = 'Bible_Hungar.xml', ['Secondary_Bible_English_NLT.xml', 'Bible_English_AKJV.xml', 'Bible_English_KJV.xml']
MARK = re.compile(r'\[\s*\([^()]*? \d+:\d+\)')
TITLE = re.compile(r'\s*((?:For Jeduthun, the choir director:|For the choir director:|A psalm\b|A song\b|A prayer\b).*)$')

def load(f):
    tree = ET.parse(f)
    chapters = {(int(b.get('bnumber')), int(c.get('cnumber'))): c
                for b in tree.getroot().iter('BIBLEBOOK') for c in b.iter('CHAPTER')}
    return tree, chapters

def verses(c):
    """Texts by verse number, so a verse the file leaves out keeps its place."""
    by = {int(v.get('vnumber')): ''.join(v.itertext()).strip() for v in c.findall('VERS')}
    return [by.get(n, '') for n in range(1, max(by, default=0) + 1)]

def write(tree, chapters, new, f):
    for key, c in chapters.items():
        for v in c.findall('VERS'):
            c.remove(v)
        for n, text in enumerate(new[key], 1):
            if text:
                ET.SubElement(c, 'VERS', vnumber=str(n)).text = text
    ET.indent(tree)
    tree.write('fixed/' + f, encoding='utf-8', xml_declaration=True)

def by_hand(e):
    """Places where Karoli divides verses differently; found by reading both texts."""
    five, six = e[(22, 5)], e[(22, 6)]
    return {
        (9, 20): e[(9, 20)] + [''],                                      # K splits 20:42
        (11, 22): e[(11, 22)][:43] + [''] + e[(11, 22)][43:],            # K splits 22:43
        (22, 5): five + six[:3], (22, 6): six[3:],                       # K chapter 6 starts at English 6:4
        (23, 64): [' '.join(e[(23, 64)][:2])] + e[(23, 64)][2:],         # K joins 64:1-2
        (42, 23): e[(42, 23)] + [''],                                    # K splits 23:56
        (43, 1): e[(43, 1)][:38] + [''] + e[(43, 1)][38:],               # K splits 1:38
        (44, 19): e[(44, 19)][:39] + [' '.join(e[(44, 19)][39:])],       # K joins 19:40-41
        (47, 13): e[(47, 13)][:11] + [' '.join(e[(47, 13)][11:13])] + e[(47, 13)][13:],  # K joins 13:12-13
    }

def split(text):
    """'a [ (Psalms 4:9) b ] [ (...) c ]' -> ['a', 'b', 'c']; other [words] stay."""
    first, *rest = MARK.split(text)
    out = [first.strip()]
    for part in rest:
        part = part.strip()
        assert part.endswith(']'), part
        out.append(part[:-1].strip())
    return out

os.makedirs('fixed', exist_ok=True)
tree, chapters = load(KAR)
kar = {}
for key, c in chapters.items():
    out = [p for t in verses(c) for p in split(t)]
    while out and not out[-1]:
        out.pop()
    kar[key] = out
write(tree, chapters, kar, KAR)

keys = sorted(kar)
for f in ENG:
    tree, chapters = load(f)
    eng = {k: verses(c) for k, c in chapters.items()}
    # A file may carry psalm titles as verse 0; NLT has them at the end of the previous psalm instead.
    titles = {k[1]: ''.join(v.itertext()).strip() for k, c in chapters.items() for v in c.findall('VERS') if v.get('vnumber') == '0'}
    for n in range(2, 151):
        last = eng[(19, n - 1)]
        m = TITLE.search(last[-1])
        if m:
            titles[n] = m.group(1)
            last[-1] = last[-1][:m.start()]
    new, unsure, wide, i = by_hand(eng), [], [], 0
    while i < len(keys):
        book, ch = keys[i]
        if keys[i] in new:
            i += 1
            continue
        if book == 19:
            # Extra Karoli verses in a psalm are its title, which comes first.
            extra = len(kar[keys[i]]) - len(eng[keys[i]])
            body, title = eng[keys[i]], titles.get(ch, '')
            if extra > 0:
                new[keys[i]] = [title] + [''] * (extra - 1) + body
            else:
                new[keys[i]] = [f'{title} {body[0]}'.strip()] + body[1:]
            i += 1
            continue
        # Chapter breaks differ: take the fewest following chapters whose totals agree, and re-cut them.
        for size in range(1, 7):
            block = keys[i:i + size]
            if block[-1][0] == book and not any(k in new for k in block) and sum(len(kar[k]) for k in block) == sum(len(eng[k]) for k in block):
                pool = [t for k in block for t in eng[k]]
                for k in block:
                    new[k], pool = pool[:len(kar[k])], pool[len(kar[k]):]
                if size > 2:
                    wide.append((book, ch, size))
                i += size
                break
        else:
            new[keys[i]] = eng[keys[i]]
            unsure.append((book, ch, len(kar[keys[i]]), len(eng[keys[i]])))
            i += 1
    # self-check: nothing of the English text is lost or duplicated
    words = lambda d: ' '.join(t for k in keys for t in d[k]).split()
    before = {k: verses(c) + [v.text for v in c.findall('VERS') if v.get('vnumber') == '0'] for k, c in chapters.items()}
    assert sorted(words(new)) == sorted(words(before)), f + ': text changed'
    write(tree, chapters, new, f)
    print(f, '| titles moved:', len(titles), '| long blocks:', wide, '| chapters to check (book, chapter, karoli, english):', unsure)
