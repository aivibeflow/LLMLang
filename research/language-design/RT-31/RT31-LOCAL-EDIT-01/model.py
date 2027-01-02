"""LocalEdit/1. Multiclass perceptrons for refusal and token rewriting."""
import json
import re
import sys
from collections import Counter, defaultdict

TOKEN = re.compile(r"-?\d+|[a-zA-Z]+|.", re.S)


def features(request, source):
    words = re.sub(r"-?\d+", "#", request.lower()).split()
    tokens = TOKEN.findall(source)
    history = []
    for i, tok in enumerate(tokens):
        # A bounded left context, no syntax parser or profile indicator.
        key = re.sub(r"-?\d+", "#", tok)
        local = [(key,), *((key, j, t) for j, t in enumerate(history[-10:][::-1]))]
        yield tok, [(w, k) for w in ["", *words] for k in local]
        history.append(key)


def classify(weights, xs, truth=None):
    scores = Counter({"copy": 0})
    for x in xs:
        scores.update(weights.get(x, {}))
    pred = max(scores, key=scores.get)
    if truth is not None and truth != pred:
        for x in xs:
            weights[x][truth] += 1
            weights[x][pred] -= 1
    return pred


def fit(rows):
    refusal, edit = defaultdict(Counter), defaultdict(Counter)
    for _ in range(4):
        for (request, source), target in rows:
            reject = target == "UNSUPPORTED"
            classify(refusal, request.lower().split(), "reject" if reject else "copy")
            if not reject:
                for (tok, xs), out in zip(features(request, source), TOKEN.findall(target), strict=True):
                    action = "copy" if tok == out else "number" if out in request.split() and out.lstrip("-").isdigit() else out
                    classify(edit, xs, action)
    return refusal, edit


def predict(model, prompt):
    refusal, edit = model
    request, source = prompt
    if classify(refusal, request.lower().split()) == "reject":
        return "UNSUPPORTED"
    number = re.search(r"-?\d+", request)
    result = []
    for tok, xs in features(request, source):
        action = classify(edit, xs)
        if action == "copy":
            action = tok
        elif action == "number" and number:
            action = number.group()
        result.append(action)
    return "".join(result)


if __name__ == "__main__":
    training, prompt = json.load(sys.stdin)
    sys.stdout.write(predict(fit(training), prompt))
