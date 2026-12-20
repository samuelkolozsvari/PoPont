# Converts a USFX Bible (open-bibles) to the Zefania XML PoPont imports. The book names come from the file itself.
# python3 usfx_to_zefania.py in.usfx.xml out.xml BIBLENAME
import re, sys
from xml.sax.saxutils import escape

src, out, name = sys.argv[1:4]
s = open(src, encoding='utf-8-sig').read()
o = ["<?xml version='1.0' encoding='utf-8'?>", f'<XMLBIBLE biblename="{name}">']
verses = 0
for n, m in enumerate(re.finditer(r'<book id="\w+">(.*?)</book>', s, re.S), 1):
    body = m.group(1)
    title = re.sub(r'\s+', ' ', re.search(r'<h>(.*?)</h>', body, re.S).group(1)).strip()
    o.append(f'  <BIBLEBOOK bnumber="{n}" bname="{escape(title)}">')
    chapters = re.split(r'<c id="(\d+)"\s*/>', body)
    for c, text in zip(chapters[1::2], chapters[2::2]):
        o.append(f'    <CHAPTER cnumber="{c}">')
        parts = re.split(r'<v id="(\d+)"\s*/>', text)
        for v, t in zip(parts[1::2], parts[2::2]):
            t = re.sub(r'<[^>]+>', '', t)
            t = re.sub(r'\s+', ' ', t).strip()
            o.append(f'      <VERS vnumber="{v}">{escape(t)}</VERS>')
            verses += 1
        o.append('    </CHAPTER>')
    o.append('  </BIBLEBOOK>')
o.append('</XMLBIBLE>')
open(out, 'w', encoding='utf-8').write('\n'.join(o))
print(n, 'books', verses, 'verses')
