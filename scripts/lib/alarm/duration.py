#!/usr/bin/env python3
"""Turn a human duration into whole seconds.

A bare number means minutes. Accepts digits with a point or comma, written
numbers, fractions and units in English or Dutch:
  4, four, 4., four point five, 10,9, 10.9, ,5
  1h30m, 1 hour 30, 1 hour and a quarter, an hour and a half
  half an hour, quarter, three quarters of an hour, drie kwartier, anderhalf uur
Prints the seconds, or exits 1 with a message on stderr.
"""

import re
import sys

UNITS = {
    1: "s sec secs second seconds seconde seconden",
    60: "m min mins minute minutes minuut minuten",
    900: "kwartier kwartieren",
    3600: "h hr hrs hour hours u uur uren",
}
UNIT_SECONDS = {word: secs for secs, words in UNITS.items() for word in words.split()}
SMALLER_UNIT = {3600: 60, 900: 60, 60: 1, 1: 1}

ONES = {
    "zero": 0, "nul": 0, "one": 1, "two": 2, "twee": 2, "three": 3, "drie": 3,
    "four": 4, "vier": 4, "five": 5, "vijf": 5, "six": 6, "zes": 6,
    "seven": 7, "zeven": 7, "eight": 8, "acht": 8, "nine": 9, "negen": 9,
}
TEENS = {
    "ten": 10, "tien": 10, "eleven": 11, "elf": 11, "twelve": 12, "twaalf": 12,
    "thirteen": 13, "dertien": 13, "fourteen": 14, "veertien": 14,
    "fifteen": 15, "vijftien": 15, "sixteen": 16, "zestien": 16,
    "seventeen": 17, "zeventien": 17, "eighteen": 18, "achttien": 18,
    "nineteen": 19, "negentien": 19,
}
TENS = {
    "twenty": 20, "twintig": 20, "thirty": 30, "dertig": 30, "forty": 40,
    "fourty": 40, "veertig": 40, "fifty": 50, "vijftig": 50, "sixty": 60,
    "zestig": 60, "seventy": 70, "zeventig": 70, "eighty": 80, "tachtig": 80,
    "ninety": 90, "negentig": 90,
}
NUMBER_WORDS = {**ONES, **TEENS, **TENS}
FRACTIONS = {
    "half": 0.5, "halve": 0.5, "halves": 0.5, "quarter": 0.25, "quarters": 0.25,
    "kwart": 0.25, "third": 1 / 3, "thirds": 1 / 3,
}
ARTICLES = {"a", "an", "een", "één"}
JOINERS = {"and", "en", "plus", "&", "+"}
DECIMAL_WORDS = {"point", "punt", "comma", "komma", "dot"}
FILLER = {"in", "over", "for", "of", "van", "after", "na", "from", "now", "vanaf", "nu", "time", "tijd"}

DUTCH_COMPOUND = re.compile(
    r"^(een|één|twee|drie|vier|vijf|zes|zeven|acht|negen)[eë]n(twintig|dertig|veertig|vijftig|zestig|zeventig|tachtig|negentig)$"
)
TOKEN = re.compile(r"\d*[.,]\d+|\d+[.,]?|[a-zà-ÿ]+|[&+]")


def fail(message):
    print(message, file=sys.stderr)
    sys.exit(1)


def parse_number_token(token):
    if token[-1] in ".,":
        token = token[:-1]
    return float(token.replace(",", "."))


def word_value(word):
    if word in NUMBER_WORDS:
        return NUMBER_WORDS[word]
    if word == "anderhalf":
        return 1.5
    match = DUTCH_COMPOUND.match(word)
    if match:
        return (1 if match[1] in ("een", "één") else ONES[match[1]]) + TENS[match[2]]
    return None


def to_seconds(text):
    tokens = TOKEN.findall(text.lower().replace("-", " "))
    if not tokens:
        fail(f"no duration in '{text}'")

    total = 0.0
    pending = None
    pending_from_fraction_only = False
    follows_number = False
    decimal_digits = None
    last_unit = None

    def push_value(value, fraction_only=False):
        nonlocal pending, pending_from_fraction_only
        if pending is None:
            pending = value
            pending_from_fraction_only = fraction_only
        else:
            pending += value
            pending_from_fraction_only = pending_from_fraction_only and fraction_only

    def close_decimal():
        nonlocal pending, decimal_digits
        if decimal_digits:
            push_value(float("0." + decimal_digits))
        decimal_digits = None

    for index, token in enumerate(tokens):
        if decimal_digits is not None:
            digit = ONES.get(token)
            if digit is not None:
                decimal_digits += str(digit)
                continue
            if token.isdigit():
                decimal_digits += token
                continue
            close_decimal()

        if token[0].isdigit() or token[0] in ".,":
            push_value(parse_number_token(token))
            follows_number = True
            continue

        value = word_value(token)
        if value is not None:
            if pending is not None and follows_number and pending >= 20 and pending % 10 == 0 and value < 10:
                pending += value
            else:
                push_value(value)
            follows_number = True
            continue

        if token in DECIMAL_WORDS:
            decimal_digits = ""
            continue

        if token in FRACTIONS:
            fraction = FRACTIONS[token]
            if pending is not None and follows_number:
                pending *= fraction
                pending_from_fraction_only = pending < 1
            else:
                push_value(fraction, fraction_only=True)
            follows_number = False
            continue

        if token in ARTICLES:
            if pending is None:
                pending = 1.0
                pending_from_fraction_only = False
                follows_number = True
            continue

        if token in UNIT_SECONDS:
            unit = UNIT_SECONDS[token]
            total += (1.0 if pending is None else pending) * unit
            pending = None
            follows_number = False
            last_unit = unit
            continue

        if token in JOINERS or token in FILLER:
            follows_number = False
            continue

        fail(f"unknown word '{token}' in '{text}'")

    close_decimal()

    if pending is not None:
        if last_unit is None:
            total += pending * (3600 if pending_from_fraction_only else 60)
        elif pending < 1:
            total += pending * last_unit
        else:
            total += pending * SMALLER_UNIT[last_unit]

    seconds = round(total)
    if seconds <= 0:
        fail(f"duration '{text}' must be longer than zero")
    return seconds


if __name__ == "__main__":
    print(to_seconds(" ".join(sys.argv[1:])))
