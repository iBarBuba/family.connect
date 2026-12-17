#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Write every Serbian Latin string from the Cyrillic beside it.

Serbian ships in two scripts and is translated once. The Cyrillic (`sr`) in the
files below is the SOURCE OF TRUTH, edited there like any other language; the
Latin (`sr-Latn`) is transliterated from it, never translated separately.

    python3 tools/i18n/regenerate_serbian.py           # writes the Latin
    python3 tools/i18n/regenerate_serbian.py --check   # CI: writes nothing, exits 1 if owed

There is no list of translations here on purpose. This script used to write the
apps' files from its own copy of the Serbian; strings were added to the files
and not to the copy, and from September 2026 it could not run at all (#201).

Only the Latin is ever written, and a file whose Latin is right is not touched.
"""

import difflib
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]

# Where a string keeps its languages side by side, as {"sr": …, "sr-Latn": …}.
CATALOGUES = [
    'ios/FamilyConnect/Localizable.xcstrings',
    'ios/FamilyConnect/AppShortcuts.xcstrings',
    'ios/FamilyConnect/InfoPlist.xcstrings',
    'web/i18n/web.json',
    'win/i18n/win.json',
    'linux/i18n/linux.json',
    'server/i18n/push.json',
]

# Android keeps a file per language instead, and the Latin one is the Cyrillic
# one transliterated whole — but for these two lines, which name the language.
ANDROID = 'android/app/src/main/res/values-sr/strings.xml'
ANDROID_LATIN = 'android/app/src/main/res/values-b+sr+Latn/strings.xml'
ANDROID_LINES = [
    ('<!-- sr. Informal register — see values/strings.xml. -->',
     '<!-- sr-Latn. Informal register — see values/strings.xml.'
     ' Transliterated from values-sr, never translated separately. -->'),
    ('<string name="push_language">sr</string>',
     '<string name="push_language">sr-Latn</string>'),
]

# Serbian Cyrillic → Latin. A true 1:1 mapping, which is the whole reason the
# Latin set can be generated rather than translated a second time. Latin
# characters (product names like "Family Connect", "Mac") pass through
# untouched.
TRANSLIT = {
    'а': 'a', 'б': 'b', 'в': 'v', 'г': 'g', 'д': 'd', 'ђ': 'đ', 'е': 'e', 'ж': 'ž',
    'з': 'z', 'и': 'i', 'ј': 'j', 'к': 'k', 'л': 'l', 'љ': 'lj', 'м': 'm', 'н': 'n',
    'њ': 'nj', 'о': 'o', 'п': 'p', 'р': 'r', 'с': 's', 'т': 't', 'ћ': 'ć', 'у': 'u',
    'ф': 'f', 'х': 'h', 'ц': 'c', 'ч': 'č', 'џ': 'dž', 'ш': 'š',
}

CYRILLIC = re.compile('[\u0400-\u04ff]')


def to_latin(text):
    out = []
    for i, ch in enumerate(text):
        lower = ch.lower()
        if lower not in TRANSLIT:
            out.append(ch)
            continue
        latin = TRANSLIT[lower]
        if ch == lower:
            out.append(latin)
            continue
        # An upper-case digraph is "Lj" normally and "LJ" only inside a run of
        # capitals — a sentence-case string must not shout.
        next_ch = text[i + 1:i + 2]
        if len(latin) > 1 and next_ch.isupper():
            out.append(latin.upper())
        else:
            out.append(latin[0].upper() + latin[1:])
    return ''.join(out)


def foreign(text):
    """The Cyrillic letters Serbian does not have (a Russian "й", say), which
    would otherwise go out as Cyrillic in the middle of a Latin word."""
    return sorted(set(CYRILLIC.findall(to_latin(text))))


def latin_of(value):
    """A string's `sr` in Latin, whatever its shape: a sentence, a plural, a
    substitution. Everything around the words (a state, a format specifier, a
    plural category) is ASCII already and comes through as it is."""
    if isinstance(value, dict):
        return {k: latin_of(v) for k, v in value.items()}
    if isinstance(value, list):
        return [latin_of(v) for v in value]
    return to_latin(value) if isinstance(value, str) else value


# --------------------------------------------------------------- catalogues

def xcode(obj, indent=0):
    """Xcode's String Catalog style, which is not quite anybody else's JSON."""
    pad = '  ' * indent
    inner = '  ' * (indent + 1)
    if isinstance(obj, dict):
        if not obj:
            # Xcode writes an empty object with a blank line inside it.
            return '{\n\n' + pad + '}'
        return ('{\n' + ',\n'.join(
            inner + json.dumps(k, ensure_ascii=False) + ' : ' + xcode(v, indent + 1)
            for k, v in obj.items()) + '\n' + pad + '}')
    return json.dumps(obj, ensure_ascii=False)


def serialized(name, data):
    if name.endswith('.xcstrings'):
        return xcode(data)
    return json.dumps(data, ensure_ascii=False, indent=2) + '\n'


def derive(node, key, owed, errors):
    """`node` with every `sr-Latn` made from the `sr` beside it. The string each
    one belongs to goes on `owed` when its Latin was not that already."""
    if not isinstance(node, dict):
        return node
    if 'sr' not in node:
        if 'sr-Latn' in node:
            errors.append('%r has Serbian Latin and no Cyrillic to write it from' % key)
        # The languages of a string sit under its key, in "localizations" in a
        # String Catalog and directly in the other four.
        return {k: derive(v, key if k == 'localizations' else k, owed, errors)
                for k, v in node.items()}
    letters = foreign(json.dumps(node['sr'], ensure_ascii=False))
    if letters:
        errors.append('%r has letters Serbian does not: %s' % (key, ' '.join(letters)))
    latin = latin_of(node['sr'])
    if node.get('sr-Latn') != latin:
        owed.append(key)
    out = {}
    for lang, value in node.items():
        if lang == 'sr-Latn':
            continue
        out[lang] = value
        if lang == 'sr':
            out['sr-Latn'] = latin  # languages are in alphabetical order
    return out


def catalogue(name, checking):
    path = ROOT / name
    original = path.read_text(encoding='utf-8')
    data = json.loads(original)
    owed, errors = [], []
    derived = derive(data, name, owed, errors)
    if owed and not errors and not checking:
        # A run that changes one string must not reformat five thousand lines.
        if serialized(name, data) != original:
            errors.append('the file is not in the style this script writes; '
                          'restore its formatting first')
        else:
            write(path, serialized(name, derived))
    return ['%r' % key for key in owed], errors


# ------------------------------------------------------------------ android

def android(checking):
    cyrillic = (ROOT / ANDROID).read_text(encoding='utf-8')
    path = ROOT / ANDROID_LATIN
    errors = []
    letters = foreign(cyrillic)
    if letters:
        errors.append('values-sr has letters Serbian does not: %s' % ' '.join(letters))
    latin = to_latin(cyrillic)
    for line, replacement in ANDROID_LINES:
        if latin.count(line) != 1:
            errors.append('values-sr should have this exactly once: %s' % line)
        latin = latin.replace(line, replacement)
    current = path.read_text(encoding='utf-8')
    owed = [line for line in difflib.unified_diff(
        current.splitlines(), latin.splitlines(), lineterm='', n=0)
        if re.match(r'[-+](?![-+]{2} )', line)]
    if latin != current and not owed:
        owed = ['the line endings at the end of the file']
    if owed and not errors and not checking:
        write(path, latin)
    return owed, errors


def write(path, text):
    with path.open('w', encoding='utf-8', newline='\n') as f:
        f.write(text)


def main():
    arguments = sys.argv[1:]
    if arguments not in ([], ['--check']):
        raise SystemExit('usage: regenerate_serbian.py [--check]')
    checking = bool(arguments)
    results = [(name, catalogue(name, checking)) for name in CATALOGUES]
    results.append((ANDROID_LATIN, android(checking)))

    failed = False
    for name, (owed, errors) in results:
        for error in errors:
            print('%s: %s' % (name, error))
        if owed:
            print('%s: %s' % (name, 'Latin is not what the Cyrillic says:' if checking or errors
                              else 'wrote the Latin of:'))
            for line in owed:
                print('    ' + line)
        failed = failed or bool(errors) or (checking and bool(owed))
    if failed:
        print('Serbian Latin is owed. Edit the Cyrillic (sr) if it is wrong, then run '
              'python3 tools/i18n/regenerate_serbian.py' if checking
              else 'The files named above with an error were not written.')
        return 1
    print('Serbian Latin matches the Cyrillic in %d files.' % len(results))
    return 0


if __name__ == '__main__':
    sys.exit(main())
