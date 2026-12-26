"""Exercise the semantic distinctions on development-only records."""
from copy import deepcopy
from check import claims, require

rows = []
for phase in ('prime', 'edit', 'repeat', 'replace', 'unoptimized'):
    k = 9 if phase in ('replace', 'unoptimized') else 1
    for role in ('warm', 'fresh'):
        rows.append(dict(subject=['dev', phase, role], native=[k-13, k, k+7],
                         recorded=str(k+7), scalar=dict(exit=0, stdout='41\n', stderr=''),
                         archive=str(k), artifact=str(k), same_request=True,
                         same_response=True, same_source=True))

require(claims(rows) == dict.fromkeys('ABCDEFG', True), 'positive')
for index, key, value, failed in [
        (3, 'native', [-12, 2, 8], 'AD'),
        (3, 'recorded', '7', 'B'),
        (0, 'scalar', {}, 'C'),
        (5, 'native', [0, 1, 8], 'D'),
        (6, 'same_request', False, 'E'),
        (6, 'same_response', False, 'E'),
        (6, 'same_source', False, 'E'),
        (6, 'artifact', '1', 'F'),
        (4, 'archive', '9', 'G')]:
    mutated = deepcopy(rows)
    mutated[index][key] = value
    require({k for k, v in claims(mutated).items() if not v} == set(failed), key)
print('development predicates passed')
