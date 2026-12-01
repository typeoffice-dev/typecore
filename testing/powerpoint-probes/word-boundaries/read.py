"""Turn read_words.applescript's output into readings.json: for each case, its text, its
language, PowerPoint's character count and its words as PowerPoint gives them (each with the
spaces it carries), with the character offset each word starts at.

    python3 -I read.py <cases.json> <raw.txt> <readings.json>
"""
import json
import sys

SEP = "\x1f"


def main(cases_path, raw_path, out_path):
    cases = {c["case"]: c for c in json.load(open(cases_path, encoding="utf-8"))}
    readings = []
    for line in open(raw_path, encoding="utf-8").read().splitlines():
        if not line.strip():
            continue
        name, chars, count, words = line.split("\t", 3)
        listed = words.split(SEP)[:-1] if words else []
        case = cases[name]
        offsets, at = [], 0
        for word in listed:
            found = case["text"].find(word, at)
            offsets.append(found)
            at = found + len(word) if found >= 0 else at
        readings.append({
            "case": name,
            "lang": case["lang"],
            "text": case["text"],
            "characters": int(chars),
            "words": listed,
            "starts": offsets,
            "word_count": int(count),
        })
    readings.sort(key=lambda r: list(cases).index(r["case"]))
    # The em dash a case holds is written as its escape, so the file carries no such character.
    text = json.dumps(readings, ensure_ascii=False, indent=1).replace("\u2014", "\\u2014")
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(text + "\n")
    for r in readings:
        print(r["case"], r["lang"], "|".join(r["words"]))


if __name__ == "__main__":
    main(*sys.argv[1:])
