#include <stddef.h>
#include <stdint.h>

// Inputs in this fixture are tiny immutable sorted arrays. The step bound
// turns a nondecreasing mutant into a distinguishable incomplete result.
int search(const int32_t *items, size_t size, int32_t key, size_t *steps) {
    size_t low = 0;
    size_t high = size;
    *steps = 0;
    while (low < high) {
        if (*steps == size + 1) return -2;
        ++*steps;
        size_t middle = low + (high - low) / 2;
        if (items[middle] == key) return (int)middle;
        if (items[middle] < key) {
#ifdef MUTATE
            low = middle;
#else
            low = middle + 1;
#endif
        } else {
            high = middle;
        }
    }
    return -1;
}

// Only positions in [low, high) may be modified.
void sort_window(int32_t *items, size_t low, size_t high) {
    for (size_t pos = low; pos < high; ++pos) {
        size_t minimum = pos;
        for (size_t scan = pos + 1; scan < high; ++scan) {
            if (items[scan] < items[minimum]) minimum = scan;
        }
#ifndef MUTATE
        int32_t previous = items[pos];
#endif
        items[pos] = items[minimum];
#ifndef MUTATE
        items[minimum] = previous;
#endif
    }
}

struct link {
    int32_t previous;
    int32_t next;
};

void connect(struct link *arena, size_t left, size_t right) {
    arena[left].next = (int32_t)right;
#ifndef MUTATE
    arena[right].previous = (int32_t)left;
#endif
}

struct tree {
    int32_t left;
    int32_t right;
};

// The caller supplies an acyclic finite tree. A nonnegative index refers
// to a row. The artificial limit makes a checked machine bound testable.
int tree_count(const struct tree *arena, int32_t index, uint64_t limit, uint64_t *count) {
    if (index < 0) {
        *count = 0;
        return 1;
    }
    uint64_t left, right;
    int32_t right_index = arena[index].right;
#ifdef MUTATE
    right_index = arena[index].left;
#endif
    if (!tree_count(arena, arena[index].left, limit, &left) ||
        !tree_count(arena, right_index, limit, &right) ||
        left >= limit || right >= limit - left) return 0;
    *count = 1 + left + right;
    return 1;
}
