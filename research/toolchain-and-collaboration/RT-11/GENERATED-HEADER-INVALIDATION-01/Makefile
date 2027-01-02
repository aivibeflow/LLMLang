.PHONY: all
all: probe.o

probe.o: probe.c
	$(CC) -std=c17 -O2 -Wall -Wextra -Werror -MMD -MP -c probe.c -o probe.o

-include probe.d
