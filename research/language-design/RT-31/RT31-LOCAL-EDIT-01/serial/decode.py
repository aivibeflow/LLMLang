# Appended to the model definitions by study.py before isolated execution.
training, (request, source) = json.load(sys.stdin)
model = fit(training)
for clause in request.split(" and "):
    source = predict(model, [clause, source])
    if source == "UNSUPPORTED":
        break
sys.stdout.write(source)
