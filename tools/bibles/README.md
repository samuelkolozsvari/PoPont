# Bible file tools

Small Python scripts used to prepare Bible XML files (Zefania format) before importing them. They need only Python 3.

- `convert_to_karoli.py`: makes copies of the English files whose verse numbers follow the Károli Bible (psalm titles as verse 1, moved verses).
- `hungarian_names.py file.xml`: writes Hungarian book names into a file.
- `usfx_to_zefania.py in.usfx.xml out.xml NAME`: converts a USFX Bible (for example from open-bibles) to Zefania.
- `shift_romanian_psalms.py` and `romanian_to_karoli.py`: bring the Romanian Bible's verse numbers in line with Károli, run in that order after the conversion.
