# Moves the psalm title of the Romanian file out of verse 1 into its own verse (two for 51, 52, 54, 60),
# so psalm verse numbers match Károli. Psalms Károli also leaves inside verse 1 stay as they are.
# python3 shift_romanian_psalms.py Bible_Hungar.xml Romanian.xml
import re, sys
from xml.sax.saxutils import unescape

def count(chapter): return len(re.findall('<VERS', chapter))
kar = open(sys.argv[1], encoding='utf-8').read()
ro = open(sys.argv[2], encoding='utf-8').read()
book = lambda s: re.search(r'<BIBLEBOOK bnumber="19"[^>]*>(.*?)</BIBLEBOOK>', s, re.S).group(1)
chapters = lambda s: {int(c.group(1)): c.group(2) for c in re.finditer(r'<CHAPTER cnumber="(\d+)">(.*?)</CHAPTER>', book(s), re.S)}
kar_ch = chapters(kar)

def fix(m):
    n, body = int(m.group(1)), m.group(2)
    extra = count(kar_ch[n]) - count(body)
    first = re.search(r'<VERS vnumber="1">\((.*?)\) (.*?)</VERS>', body, re.S)
    if extra <= 0 or not first:
        return m.group(0)
    title, rest = first.group(1), first.group(2)
    titles = re.split(r' (?=Făcut)', title, maxsplit=1) if extra == 2 else [title]
    assert len(titles) == extra, (n, titles)
    verses = [f'      <VERS vnumber="{i + 1}">{t}</VERS>' for i, t in enumerate(titles)]
    verses.append(f'      <VERS vnumber="{extra + 1}">{rest}</VERS>')
    for v in re.finditer(r'<VERS vnumber="(\d+)">(.*?)</VERS>', body[first.end():], re.S):
        verses.append(f'      <VERS vnumber="{int(v.group(1)) + extra}">{v.group(2)}</VERS>')
    return f'<CHAPTER cnumber="{n}">\n' + '\n'.join(verses) + '\n    </CHAPTER>'

start = ro.index('<BIBLEBOOK bnumber="19"')
end = ro.index('</BIBLEBOOK>', start)
new = re.sub(r'<CHAPTER cnumber="(\d+)">(.*?)</CHAPTER>', fix, ro[start:end], flags=re.S)
open(sys.argv[2], 'w', encoding='utf-8').write(ro[:start] + new + ro[end:])
