// SPDX-License-Identifier: MIT
/* The whole interface between the Rust side and the card. Plain C, so another maker's card can be put behind it.
 *
 * Rules: every call for one `card` comes from one thread. No call throws. A return value of 0 is success, any other
 * is the CUDA error number; card_error_text() names it. card_start() only queues work, it never waits for it. */
#ifndef DSP_CARD_H
#define DSP_CARD_H
#ifdef __cplusplus
extern "C" {
#endif

typedef struct card card;
typedef struct card_chain card_chain;

typedef struct {
    char name[128];
    unsigned char uuid[16];
    int capability;                   /* 75 for compute capability 7.5 */
    int integrated;
    unsigned long long memory_total, memory_free;
} card_info;

/* One filter stage. See src/layout.rs for the meaning of the numbers. */
typedef struct {
    int up, down, log_block, parts, blocks_per_cycle;
    const double *spectra;            /* up * parts * down spectra of `block` complex values, order as in card.cu */
    const double *forward, *inverse;  /* twiddle tables: block/2 and block complex values */
} card_stage;

int card_count(int *count);
int card_describe(int index, card_info *info);
const char *card_error_text(int error);

/* Closing the last card of the process lets go of the hardware, so that it can go back to sleep. */
int card_open(int index, int urgent, card **out);
void card_close(card *c);

/* Bytes of card memory that card_chain_open() would take. */
unsigned long long card_chain_bytes(const card_stage *stages, int count, int channels);
int card_chain_open(card *c, const card_stage *stages, int count, const double *rows, int channels, int slots, card_chain **out);
void card_chain_close(card_chain *ch);

/* Page-locks memory that belongs to the caller, so that copies run at full speed and without the processor. */
int card_pin(void *memory, unsigned long long bytes);
void card_unpin(void *memory);

/* Queues one cycle. in: one block of old samples, then the cycle's new ones. out: the cycle's output, or NULL when only
 * the state has to follow. fresh: forget everything before `in`. */
int card_start(card_chain *ch, int channel, int slot, const double *in, double *out, int fresh);
/* 0 finished, -1 still running, otherwise an error. */
int card_poll(card_chain *ch, int channel, int slot);

/* Fire drills for the tests: 1 = keep the card busy for `amount` ms, 2 = crash the program's work on the card. */
int card_drill(card *c, int kind, int amount);

#ifdef __cplusplus
}
#endif
#endif
