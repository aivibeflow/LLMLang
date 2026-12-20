/* Record exact continuations using the pinned upstream model and tokenizer implementation. */
#define main upstream_main
#include "run.c"
#undef main

int main(int argc, char **argv) {
    if (argc != 5) return 2;
    const int limit = atoi(argv[4]);
    if (limit != 80 && limit != 16 && limit != 0) return 2;
    Transformer transformer;
    if (limit) build_transformer(&transformer, argv[1]);
    Tokenizer tokenizer;
    build_tokenizer(&tokenizer, argv[2], 32000);
    const char *prompt = argv[3];
    int *prompt_tokens = calloc(strlen(prompt) + 3, sizeof(*prompt_tokens));
    if (!prompt_tokens) return 2;
    int count = 0;
    encode(&tokenizer, (char *)prompt, 1, 0, prompt_tokens, &count);
    if (count < 1 || (limit > 0 && count + limit > 256)) {
        fprintf(stderr, "prompt and completion exceed the declared context\n");
        return 3;
    }
    printf("prompt");
    for (int i = 0; i < count; ++i) printf(" %d", prompt_tokens[i]);
    puts("");
    if (limit == 0) {
        /* Tokenizer-only feasible-response control. No model is loaded or called. */
        for (int i = 1; i < count; ++i) {
            const unsigned char *piece = (const unsigned char *)decode(
                &tokenizer, prompt_tokens[i-1], prompt_tokens[i]);
            printf("token %d ", prompt_tokens[i]);
            for (size_t j = 0; piece[j] != 0; ++j) printf("%02x", piece[j]);
            puts("");
        }
        free(prompt_tokens);
        free_tokenizer(&tokenizer);
        return 0;
    }
    Sampler sampler;
    build_sampler(&sampler, transformer.config.vocab_size, 0.0f, 1.0f, 37);
    int token = prompt_tokens[0];
    int pos = 0;
    for (; pos < count - 1; ++pos) {
        forward(&transformer, token, pos);
        token = prompt_tokens[pos + 1];
    }
    for (int emitted = 0; emitted < limit; ++emitted, ++pos) {
        float *logits = forward(&transformer, token, pos);
        int next = sample(&sampler, logits);
        if (next == 1) {
            printf("stop %d\n", next);
            break;
        }
        const unsigned char *piece = (const unsigned char *)decode(&tokenizer, token, next);
        printf("token %d ", next);
        for (size_t i = 0; piece[i] != 0; ++i) printf("%02x", piece[i]);
        puts("");
        token = next;
    }
    free(prompt_tokens);
    free_sampler(&sampler);
    free_tokenizer(&tokenizer);
    free_transformer(&transformer);
    return 0;
}
