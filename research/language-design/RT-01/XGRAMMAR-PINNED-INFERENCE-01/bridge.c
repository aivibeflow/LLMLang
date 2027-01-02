/* Expose the pinned llama2.c implementation without changing its forward pass. */
#define main research_unused_cli
#include "run.c"
#undef main

static Transformer model;
static Tokenizer tokenizer;

void research_init(char *weights, char *vocabulary) {
    build_transformer(&model, weights);
    build_tokenizer(&tokenizer, vocabulary, model.config.vocab_size);
}

int research_vocab_size(void) { return model.config.vocab_size; }
int research_seq_len(void) { return model.config.seq_len; }

int research_encode(char *text, int *out) {
    int length = 0;
    encode(&tokenizer, text, 1, 0, out, &length);
    return length;
}

char *research_piece(int previous, int token) {
    return decode(&tokenizer, previous, token);
}

float *research_logits(int token, int position) {
    return forward(&model, token, position);
}

void research_close(void) {
    free_tokenizer(&tokenizer);
    free_transformer(&model);
}
