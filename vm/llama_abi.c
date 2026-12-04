/*
 * Sizes of the llama.cpp structs that cross the FFI boundary by value, compiled
 * against the real llama.h. rust/src/ffi/llama.rs compares them with its own
 * definitions before calling llama.cpp, so a header update that changes a
 * struct fails with a log line instead of corrupting the stack.
 */
#include <stddef.h>

#include "llama.h"

size_t pvm_sizeof_llama_model_params(void) { return sizeof(struct llama_model_params); }
size_t pvm_sizeof_llama_context_params(void) { return sizeof(struct llama_context_params); }
size_t pvm_sizeof_llama_sampler_chain_params(void) { return sizeof(struct llama_sampler_chain_params); }
size_t pvm_sizeof_llama_batch(void) { return sizeof(struct llama_batch); }
