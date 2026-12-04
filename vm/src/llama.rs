//! Declarations for the parts of llama.cpp (`llama.h`) the payload uses.
//! The structs passed by value mirror `llama.h` by hand; `check_abi` catches drift.

use std::ffi::{c_char, c_int, c_void};

pub enum LlamaModel {}
pub enum LlamaContext {}
pub enum LlamaSampler {}
pub enum LlamaVocab {}
pub enum LlamaMemory {}

pub type LlamaLogCallback =
    extern "C" fn(level: c_int, text: *const c_char, user_data: *mut c_void);

/// `enum llama_load_mode` and `enum llama_lazy_mode` values used by the payload.
pub const LLAMA_LOAD_MODE_NONE: i32 = 0;
pub const LLAMA_LAZY_MODE_OFF: i32 = 0;
/// Lets the sampler pick a random seed.
pub const LLAMA_DEFAULT_SEED: u32 = 0xFFFF_FFFF;

#[repr(C)]
pub struct LlamaModelParams {
    devices: *mut c_void,
    tensor_buft_overrides: *const c_void,
    n_gpu_layers: i32,
    split_mode: i32,
    pub load_mode: i32,
    pub lazy_mode: i32,
    main_gpu: i32,
    tensor_split: *const f32,
    progress_callback: *mut c_void,
    progress_callback_user_data: *mut c_void,
    kv_overrides: *const c_void,
    vocab_only: bool,
    check_tensors: bool,
    use_extra_bufts: bool,
    no_host: bool,
    no_alloc: bool,
    load_mtp: bool,
}

#[repr(C)]
pub struct LlamaContextParams {
    pub n_ctx: u32,
    pub n_batch: u32,
    pub n_ubatch: u32,
    pub n_seq_max: u32,
    pub n_rs_seq: u32,
    pub n_outputs_max: u32,
    pub n_outputs_max_per_seq: u32,
    pub n_threads: i32,
    pub n_threads_batch: i32,
    ctx_type: i32,
    rope_scaling_type: i32,
    pooling_type: i32,
    attention_type: i32,
    flash_attn_type: i32,
    rope_freq_base: f32,
    rope_freq_scale: f32,
    yarn_ext_factor: f32,
    yarn_attn_factor: f32,
    yarn_beta_fast: f32,
    yarn_beta_slow: f32,
    yarn_orig_ctx: u32,
    defrag_thold: f32,
    cb_eval: *mut c_void,
    cb_eval_user_data: *mut c_void,
    type_k: i32,
    type_v: i32,
    moe_cache_size: usize,
    moe_cache_cpu_share: f32,
    abort_callback: *mut c_void,
    abort_callback_data: *mut c_void,
    embeddings: bool,
    offload_kqv: bool,
    no_perf: bool,
    op_offload: bool,
    swa_full: bool,
    kv_unified: bool,
    samplers: *mut c_void,
    n_samplers: usize,
    ctx_other: *mut LlamaContext,
}

#[repr(C)]
pub struct LlamaSamplerChainParams {
    no_perf: bool,
}

#[repr(C)]
pub struct LlamaBatch {
    n_tokens: i32,
    token: *mut i32,
    embd: *mut f32,
    pos: *mut i32,
    n_seq_id: *mut i32,
    seq_id: *mut *mut i32,
    logits: *mut i8,
}

extern "C" {
    // From llama_abi.c, compiled against the real llama.h.
    fn pvm_sizeof_llama_model_params() -> usize;
    fn pvm_sizeof_llama_context_params() -> usize;
    fn pvm_sizeof_llama_sampler_chain_params() -> usize;
    fn pvm_sizeof_llama_batch() -> usize;

    pub fn llama_log_set(log_callback: Option<LlamaLogCallback>, user_data: *mut c_void);
    pub fn llama_backend_init();
    pub fn llama_backend_free();

    pub fn llama_model_default_params() -> LlamaModelParams;
    pub fn llama_model_load_from_file(
        path: *const c_char,
        params: LlamaModelParams,
    ) -> *mut LlamaModel;
    pub fn llama_model_free(model: *mut LlamaModel);

    pub fn llama_context_default_params() -> LlamaContextParams;
    pub fn llama_init_from_model(
        model: *mut LlamaModel,
        params: LlamaContextParams,
    ) -> *mut LlamaContext;
    pub fn llama_free(context: *mut LlamaContext);
    pub fn llama_get_memory(context: *const LlamaContext) -> *mut LlamaMemory;
    pub fn llama_memory_clear(memory: *mut LlamaMemory, data: bool);

    pub fn llama_sampler_chain_default_params() -> LlamaSamplerChainParams;
    pub fn llama_sampler_chain_init(params: LlamaSamplerChainParams) -> *mut LlamaSampler;
    pub fn llama_sampler_chain_add(chain: *mut LlamaSampler, sampler: *mut LlamaSampler);
    pub fn llama_sampler_init_top_k(k: i32) -> *mut LlamaSampler;
    pub fn llama_sampler_init_top_p(p: f32, min_keep: usize) -> *mut LlamaSampler;
    pub fn llama_sampler_init_temp(t: f32) -> *mut LlamaSampler;
    pub fn llama_sampler_init_dist(seed: u32) -> *mut LlamaSampler;
    pub fn llama_sampler_free(sampler: *mut LlamaSampler);

    pub fn llama_model_get_vocab(model: *const LlamaModel) -> *const LlamaVocab;
    pub fn llama_tokenize(
        vocab: *const LlamaVocab,
        text: *const c_char,
        text_len: i32,
        tokens: *mut i32,
        max_tokens: i32,
        add_special: bool,
        parse_special: bool,
    ) -> i32;

    pub fn llama_batch_get_one(tokens: *mut i32, n_tokens: i32) -> LlamaBatch;
    pub fn llama_decode(context: *mut LlamaContext, batch: LlamaBatch) -> c_int;
    pub fn llama_sampler_sample(
        sampler: *mut LlamaSampler,
        context: *mut LlamaContext,
        idx: i32,
    ) -> i32;
    pub fn llama_vocab_is_eog(vocab: *const LlamaVocab, token: i32) -> bool;
    pub fn llama_token_to_piece(
        vocab: *const LlamaVocab,
        token: i32,
        buf: *mut c_char,
        length: i32,
        lstrip: i32,
        special: bool,
    ) -> i32;
}

/// Checks that the structs passed by value match the llama.h the payload was built
/// against. A mismatch would corrupt the stack, so every one is logged and reported.
pub fn check_abi() -> Result<(), String> {
    let checks = unsafe {
        [
            (
                "llama_model_params",
                std::mem::size_of::<LlamaModelParams>(),
                pvm_sizeof_llama_model_params(),
            ),
            (
                "llama_context_params",
                std::mem::size_of::<LlamaContextParams>(),
                pvm_sizeof_llama_context_params(),
            ),
            (
                "llama_sampler_chain_params",
                std::mem::size_of::<LlamaSamplerChainParams>(),
                pvm_sizeof_llama_sampler_chain_params(),
            ),
            (
                "llama_batch",
                std::mem::size_of::<LlamaBatch>(),
                pvm_sizeof_llama_batch(),
            ),
        ]
    };
    let mismatches: Vec<String> = checks
        .iter()
        .filter(|(_, rust, c)| rust != c)
        .map(|(name, rust, c)| format!("{name}: Rust {rust} bytes, llama.h {c} bytes"))
        .collect();
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "llama.cpp ABI mismatch, update src/llama.rs: {}",
            mismatches.join("; ")
        ))
    }
}
