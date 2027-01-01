"""An AI that knows nothing at first and learns from `muni practice`.

    muni practice greeter.muni --engine "python3 examples/learner.py" \\
                               --learn "python3 examples/learner.py"

It keeps one number for each cue, level and answer: how near the goal was one tick later.
Replace `answer` and `learn` with a model of your own. Needs nothing but Python 3.
"""

import json
import os
import random
import sys

MEMORY = os.environ.get("LEARNER_MEMORY", "learner.json")
# Stay silent, or ask for a little, some or much.
ANSWERS = [None, 0.0, 0.5, 1.0]
REFUSED = 1.0  # What a suggestion costs that was not safe.


def key(cue, level):
    return f"{cue['signal']}|{cue['cue']}|{int(level * 20)}"


def load():
    try:
        with open(MEMORY) as f:
            return json.load(f)
    except FileNotFoundError:
        return {}


def answer(memory, cue, practising):
    """An index into ANSWERS."""
    known = memory.get(key(cue, cue["level"]))
    if known is None or practising and random.random() < 0.3:
        return random.randrange(len(ANSWERS))
    return min(range(len(ANSWERS)), key=lambda i: known[i][0] if known[i][1] else float("inf"))


def serve():
    memory, practising = load(), os.environ.get("MUNI_PRACTICE") == "1"
    random.seed(os.environ.get("MUNI_SEED", "1"))
    for line in sys.stdin:
        m = json.loads(line)
        if m["type"] == "hello":
            reply = {"type": "hello", "protocol": 1, "name": "learner"}
        else:
            strength = ANSWERS[answer(memory, m, practising)]
            reply = {"type": "reading", "id": m["id"], "degree": 0.0 if strength is None else 1.0,
                     "intensity": strength or 0.0, "state": "observed.assessing"}
        print(json.dumps(reply), flush=True)


def learn(file):
    memory = {}
    with open(file) as f:
        for line in f:
            lesson = json.loads(line)
            tick = lesson["tick"]
            refused = any(c["verdict"] == "not_safe_now" for c in tick["candidates"])
            cost = lesson["next_goal_gap"] + (REFUSED if refused else 0.0)
            for cue in tick["cues"]:
                chosen = ANSWERS.index(cue["intensity"]) if cue["degree"] >= 0.5 else 0
                row = memory.setdefault(key(cue, cue["level"]), [[0.0, 0] for _ in ANSWERS])
                mean, n = row[chosen]
                row[chosen] = [mean + (cost - mean) / (n + 1), n + 1]
    with open(MEMORY, "w") as f:
        json.dump(memory, f)


if __name__ == "__main__":
    learn(sys.argv[1]) if len(sys.argv) > 1 else serve()
