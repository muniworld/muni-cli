"""Lets a language model practise with `muni practice`.

    export LLM_URL=http://localhost:11434/v1 LLM_MODEL=llama3.2   # LLM_KEY if it needs one
    muni practice greeter.muni --timeout 60000 \\
        --engine "python3 examples/llm.py" --learn "python3 examples/llm.py"

It works with any server that has the usual `/chat/completions`. Learning writes two files:

- notes.json: for each cue, what came nearest to the goal. The model reads it with the next
  question, so it learns without any change to its weights.
- tuning.jsonl: the same as example conversations, for a program that does change them.

Needs nothing but Python 3.
"""

import json
import os
import random
import re
import sys
import urllib.request

URL = os.environ.get("LLM_URL", "http://localhost:11434/v1").rstrip("/") + "/chat/completions"
MODEL = os.environ.get("LLM_MODEL", "llama3.2")
NOTES = os.environ.get("LLM_NOTES", "notes.json")
TUNING = os.environ.get("LLM_TUNING", "tuning.jsonl")
STEPS = 10  # Levels are rounded, so that one answer serves for all that are close.
TRIES = [None, 0.0, 0.5, 1.0]  # What practice tries: silence, or a strength.
REFUSED = 1.0  # What a suggestion costs that was not safe.


def question(signal, cue, level, notes):
    learned = "".join(
        f"\nFrom practice: at level {at} the best answer was {text}." for at, text in notes.get(f"{signal}|{cue}", [])
    )
    return [
        {"role": "system", "content":
            "You are the intuition of a machine. A sensor reads a level from 0 (lowest) to 1 (highest). "
            "Say how well the level matches a phrase, and how strong the response should be. "
            'Answer only with JSON: {"degree": 0..1, "intensity": 0..1}. A degree below 0.5 means that it does not match.'
            + learned},
        {"role": "user", "content": f"Sensor: {signal}. Level: {level}. Phrase: {cue}."},
    ]


def ask(messages):
    """(degree, intensity), or None if the answer makes no sense."""
    body = json.dumps({"model": MODEL, "messages": messages, "temperature": 0, "max_tokens": 200})
    headers = {"Content-Type": "application/json"}
    if os.environ.get("LLM_KEY"):
        headers["Authorization"] = "Bearer " + os.environ["LLM_KEY"]
    with urllib.request.urlopen(urllib.request.Request(URL, body.encode(), headers), timeout=120) as r:
        text = json.load(r)["choices"][0]["message"]["content"] or ""
    found = re.search(r"\{[^{}]*\}", text)
    try:
        o = json.loads(found.group())
        return min(1.0, max(0.0, float(o["degree"]))), min(1.0, max(0.0, float(o["intensity"])))
    except (AttributeError, KeyError, TypeError, ValueError):
        print(f"no answer in {text[:80]!r}", file=sys.stderr)
        return None


def serve():
    notes, known = {}, {}
    if os.path.exists(NOTES):
        with open(NOTES) as f:
            notes = json.load(f)
    practising = os.environ.get("MUNI_PRACTICE") == "1"
    random.seed(os.environ.get("MUNI_SEED", "1"))
    for line in sys.stdin:
        m = json.loads(line)
        if m["type"] == "hello":
            reply = {"type": "hello", "protocol": 1, "name": MODEL}
        else:
            level = round(m["level"] * STEPS) / STEPS
            if practising and random.random() < 0.5:
                strength = random.choice(TRIES)
                said = (0.0, 0.0) if strength is None else (1.0, strength)
            else:
                key = (m["signal"], m["cue"], level)
                if key not in known:
                    known[key] = ask(question(*key, notes))
                said = known[key]
            reply = {"type": "none", "id": m["id"]} if said is None else {
                "type": "reading", "id": m["id"], "degree": said[0], "intensity": said[1], "state": "observed.assessing"}
        print(json.dumps(reply), flush=True)


def learn(file):
    costs = {}  # cue -> level -> answer -> costs
    with open(file) as f:
        for line in f:
            lesson = json.loads(line)
            refused = any(c["verdict"] == "not_safe_now" for c in lesson["tick"]["candidates"])
            cost = lesson["next_goal_gap"] + (REFUSED if refused else 0.0)
            for c in lesson["tick"]["cues"]:
                answer = (1.0, min(TRIES[1:], key=lambda s: abs(s - c["intensity"]))) if c["degree"] >= 0.5 else (0.0, 0.0)
                level = round(c["level"] * STEPS) / STEPS
                costs.setdefault(f"{c['signal']}|{c['cue']}", {}).setdefault(level, {}).setdefault(answer, []).append(cost)
    notes = {}
    with open(TUNING, "w") as out:
        for cue, levels in costs.items():
            for level, answers in sorted(levels.items()):
                # One lucky try proves little.
                tried = {a: sum(c) / len(c) for a, c in answers.items() if len(c) >= 3}
                if len(tried) < 2:
                    continue
                degree, intensity = min(tried, key=tried.get)
                text = json.dumps({"degree": degree, "intensity": intensity})
                notes.setdefault(cue, []).append([level, text])
                talk = question(*cue.split("|", 1), level, {}) + [{"role": "assistant", "content": text}]
                out.write(json.dumps({"messages": talk}) + "\n")
    with open(NOTES, "w") as f:
        json.dump(notes, f)


if __name__ == "__main__":
    learn(sys.argv[1]) if len(sys.argv) > 1 else serve()
