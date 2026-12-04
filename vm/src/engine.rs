//! Text generation with llama.cpp: loads a verified model and completes prompts.

use std::{
    ffi::{c_char, c_int, c_void, CString},
    os::unix::ffi::OsStrExt,
    ptr,
};

use crate::{llama, log, storage::VerifiedModel};

const CONTEXT_TOKENS: u32 = 2048;
const THREADS: i32 = 4;
pub const DEFAULT_MAX_TOKENS: u32 = 128;

/// How to pick each token. Unset, the likeliest token is always taken, so the same prompt
/// gets the same answer. A temperature above 0 picks at random among the likeliest tokens,
/// narrowed by `top_k` and `top_p` if set.
pub struct Sampling {
    pub temperature: Option<f32>,
    pub top_k: Option<u32>,
    pub top_p: Option<f32>,
}

/// Sends llama.cpp's own log lines to the payload log.
extern "C" fn log_callback(level: c_int, text: *const c_char, _user_data: *mut c_void) {
    if text.is_null() {
        return;
    }
    let priority = match level {
        4 => log::ERROR, // GGML_LOG_LEVEL_ERROR
        3 => log::WARN,  // GGML_LOG_LEVEL_WARN
        _ => log::INFO,
    };
    unsafe { log::write(priority, text) };
}

/// The loaded model, its context and the last prompt's sampler. Null while not set.
pub struct Engine {
    model: *mut llama::LlamaModel,
    context: *mut llama::LlamaContext,
    sampler: *mut llama::LlamaSampler,
}

impl Engine {
    pub fn new() -> Self {
        unsafe {
            llama::llama_log_set(Some(log_callback), ptr::null_mut());
            llama::llama_backend_init();
        }
        Self {
            model: ptr::null_mut(),
            context: ptr::null_mut(),
            sampler: ptr::null_mut(),
        }
    }

    /// Loads a verified model, replacing any loaded one.
    pub fn load(&mut self, model: VerifiedModel) -> Result<(), String> {
        self.unload();
        let result = self.load_from(&model);
        if result.is_err() {
            self.unload();
        }
        result
    }

    fn load_from(&mut self, model: &VerifiedModel) -> Result<(), String> {
        llama::check_abi()?;
        let path =
            CString::new(model.path().as_os_str().as_bytes()).map_err(|_| "bad model path")?;

        // Read the whole model into VM memory now. A mapping would read the host-backed
        // storage again whenever a page is needed, long after the hash was checked.
        let mut model_params = unsafe { llama::llama_model_default_params() };
        model_params.load_mode = llama::LLAMA_LOAD_MODE_NONE;
        model_params.lazy_mode = llama::LLAMA_LAZY_MODE_OFF;
        self.model = unsafe { llama::llama_model_load_from_file(path.as_ptr(), model_params) };
        if self.model.is_null() {
            return Err("llama.cpp could not load the model".to_string());
        }

        let mut params = unsafe { llama::llama_context_default_params() };
        params.n_ctx = CONTEXT_TOKENS;
        params.n_threads = THREADS;
        params.n_threads_batch = THREADS;
        self.context = unsafe { llama::llama_init_from_model(self.model, params) };
        if self.context.is_null() {
            return Err("llama.cpp could not create a context".to_string());
        }
        info!("Model loaded");
        Ok(())
    }

    fn unload(&mut self) {
        unsafe {
            if !self.sampler.is_null() {
                llama::llama_sampler_free(self.sampler);
            }
            if !self.context.is_null() {
                llama::llama_free(self.context);
            }
            if !self.model.is_null() {
                llama::llama_model_free(self.model);
            }
        }
        self.sampler = ptr::null_mut();
        self.context = ptr::null_mut();
        self.model = ptr::null_mut();
    }

    /// Completes `prompt` with up to `max_tokens` tokens, passing each piece of text to
    /// `on_text` as it is generated. Every prompt starts from an empty context.
    pub fn generate(
        &mut self,
        prompt: &str,
        max_tokens: u32,
        sampling: &Sampling,
        mut on_text: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.context.is_null() {
            return Err("no model is loaded".to_string());
        }
        self.set_sampler(sampling)?;
        let vocab = unsafe { llama::llama_model_get_vocab(self.model) };
        let mut tokens = tokenize(vocab, prompt)?;
        if tokens.len() + max_tokens as usize > CONTEXT_TOKENS as usize {
            return Err(format!(
                "the prompt ({} tokens) and answer do not fit in the context",
                tokens.len()
            ));
        }
        unsafe { llama::llama_memory_clear(llama::llama_get_memory(self.context), true) };

        // Decode the prompt, then repeatedly sample a token, emit it and decode it.
        // `batch` points into `tokens`, then at `token`, so both outlive the loop.
        let mut token: i32;
        let mut batch =
            unsafe { llama::llama_batch_get_one(tokens.as_mut_ptr(), tokens.len() as i32) };
        for _ in 0..max_tokens {
            if unsafe { llama::llama_decode(self.context, batch) } != 0 {
                return Err("llama.cpp could not decode".to_string());
            }
            token = unsafe { llama::llama_sampler_sample(self.sampler, self.context, -1) };
            if unsafe { llama::llama_vocab_is_eog(vocab, token) } {
                break;
            }
            on_text(&token_text(vocab, token)?)?;
            batch = unsafe { llama::llama_batch_get_one(&mut token, 1) };
        }
        Ok(())
    }

    /// Replaces the sampler. llama.cpp skips top-k at 0 and top-p at 1, and keeps only the
    /// likeliest token at temperature 0, so unset values mean always the likeliest token.
    fn set_sampler(&mut self, sampling: &Sampling) -> Result<(), String> {
        unsafe {
            if !self.sampler.is_null() {
                llama::llama_sampler_free(self.sampler);
            }
            self.sampler =
                llama::llama_sampler_chain_init(llama::llama_sampler_chain_default_params());
            if self.sampler.is_null() {
                return Err("llama.cpp could not create a sampler".to_string());
            }
            let top_k = sampling.top_k.unwrap_or(0) as i32;
            let top_p = sampling.top_p.unwrap_or(1.0);
            let temperature = sampling.temperature.unwrap_or(0.0);
            llama::llama_sampler_chain_add(self.sampler, llama::llama_sampler_init_top_k(top_k));
            llama::llama_sampler_chain_add(self.sampler, llama::llama_sampler_init_top_p(top_p, 1));
            llama::llama_sampler_chain_add(
                self.sampler,
                llama::llama_sampler_init_temp(temperature),
            );
            llama::llama_sampler_chain_add(
                self.sampler,
                llama::llama_sampler_init_dist(llama::LLAMA_DEFAULT_SEED),
            );
        }
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.unload();
        unsafe { llama::llama_backend_free() };
    }
}

/// Tokenizes `prompt`, turning the chat template's markers into special tokens.
fn tokenize(vocab: *const llama::LlamaVocab, prompt: &str) -> Result<Vec<i32>, String> {
    let mut tokens = vec![0; prompt.len() + 32];
    let count = unsafe {
        llama::llama_tokenize(
            vocab,
            prompt.as_ptr().cast(),
            prompt.len() as i32,
            tokens.as_mut_ptr(),
            tokens.len() as i32,
            true,
            true,
        )
    };
    if count < 0 {
        return Err("the prompt could not be tokenized".to_string());
    }
    tokens.truncate(count as usize);
    Ok(tokens)
}

/// The text of one token, as bytes: it may end inside a UTF-8 character.
fn token_text(vocab: *const llama::LlamaVocab, token: i32) -> Result<Vec<u8>, String> {
    let mut text = [0u8; 128];
    let size = unsafe {
        llama::llama_token_to_piece(
            vocab,
            token,
            text.as_mut_ptr().cast(),
            text.len() as i32,
            0,
            false,
        )
    };
    if size < 0 {
        return Err("a token's text is too long".to_string());
    }
    Ok(text[..size as usize].to_vec())
}
