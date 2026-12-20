# Writes Hungarian book names into the bname of a Zefania XML: python3 hungarian_names.py file.xml
import re, sys
NAMES = ['1 Mózes', '2 Mózes', '3 Mózes', '4 Mózes', '5 Mózes', 'Józsué', 'Bírák', 'Ruth', '1 Sámuel', '2 Sámuel', '1 Királyok', '2 Királyok', '1 Krónikák', '2 Krónikák', 'Ezsdrás', 'Nehémiás', 'Eszter', 'Jób', 'Zsoltárok', 'Példabeszédek', 'Prédikátor', 'Énekek éneke', 'Ézsaiás', 'Jeremiás', 'Jeremiás siralmai', 'Ezékiel', 'Dániel', 'Hóseás', 'Jóel', 'Ámósz', 'Abdiás', 'Jónás', 'Mikeás', 'Náhum', 'Habakuk', 'Zofóniás', 'Haggeus', 'Zakariás', 'Malakiás', 'Máté', 'Márk', 'Lukács', 'János', 'Apostolok cselekedetei', 'Róma', '1 Korinthus', '2 Korinthus', 'Galata', 'Efezus', 'Filippi', 'Kolossé', '1 Thesszalonika', '2 Thesszalonika', '1 Timóteus', '2 Timóteus', 'Titusz', 'Filemon', 'Zsidók', 'Jakab', '1 Péter', '2 Péter', '1 János', '2 János', '3 János', 'Júdás', 'Jelenések']
f = sys.argv[1]
s = open(f, encoding='utf-8').read()
s, n = re.subn(r'(<BIBLEBOOK bnumber="(\d+)" bname=")[^"]*"', lambda m: m.group(1) + NAMES[int(m.group(2)) - 1] + '"', s)
open(f, 'w', encoding='utf-8').write(s)
print(n, 'books renamed')
